// SPDX-License-Identifier: GPL-2.0
/*
 * Virtual panels for the Desktop. Each open of /dev/gh0st-vfb makes a
 * 320x170 RGB565 framebuffer and a keyboard beside it. A panel app runs
 * against the pair as it would against the device's own panel and
 * keyboard, and the Desktop shows its pictures in a window on the TV.
 *
 * Writes into the framebuffer are tracked by deferred I/O. read() on the
 * control fd returns the rows that changed since the last read, and poll()
 * wakes when some did, so nothing polls. write() types into the keyboard:
 * struct gh0st_vfb_key records, EV_KEY only. GH0ST_VFB_INFO names the pair.
 * GH0ST_VFB_SIZE, asked before it, gives an app that lays out on any screen
 * a framebuffer of its window's size instead of the panel's.
 *
 * Closing the control fd removes the keyboard and unregisters the
 * framebuffer. The framebuffer's memory and its damage state go in
 * fb_destroy, once the app has let go of it too.
 */

#include <linux/atomic.h>
#include <linux/fb.h>
#include <linux/input.h>
#include <linux/miscdevice.h>
#include <linux/module.h>
#include <linux/poll.h>
#include <linux/slab.h>
#include <linux/uaccess.h>
#include <linux/vmalloc.h>
#include <linux/wait.h>

/* The panel's size, which a pair has until GH0ST_VFB_SIZE asks another. */
#define VFB_W 320
#define VFB_H 170
/* The most a window on a 1080p TV asks: its own size at scale 1. */
#define VFB_MIN 64
#define VFB_MAX_W 1920
#define VFB_MAX_H 1080
/* Pairs at once: a desktop has a few panel apps open, not dozens. */
#define VFB_MAX 8

/* Rows [y0, y1) changed. */
struct gh0st_vfb_damage {
	__u32 y0;
	__u32 y1;
};

struct gh0st_vfb_info {
	/* The framebuffer's number: /dev/fbN. */
	__s32 fb;
	/* The keyboard's input device name, "inputN", for its event node. */
	char input[32];
};

struct gh0st_vfb_key {
	__u16 type;
	__u16 code;
	__s32 value;
};

/* A screen of another size for an app that lays out on any: asked before
 * INFO, so no app holds the panel it replaces. */
struct gh0st_vfb_size {
	__u32 w;
	__u32 h;
};

#define GH0ST_VFB_INFO _IOR('G', 0x01, struct gh0st_vfb_info)
#define GH0ST_VFB_SIZE _IOW('G', 0x02, struct gh0st_vfb_size)

static atomic_t vfb_count = ATOMIC_INIT(0);

/* Lives with the fb_info: an app may hold the framebuffer past the close. */
struct vfb_par {
	struct fb_deferred_io defio;
	spinlock_t lock;
	wait_queue_head_t wait;
	/* Damage not read yet; none while y0 >= y1. */
	u32 y0, y1;
	u32 h, stride;
};

struct vfb_file {
	struct fb_info *info;
	struct input_dev *input;
	/* INFO has named the framebuffer: an app may hold it now. */
	bool told;
};

static void vfb_damage(struct fb_info *info, u32 y0, u32 y1)
{
	struct vfb_par *par = info->par;
	unsigned long flags;

	y1 = min_t(u32, y1, par->h);
	if (y0 >= y1)
		return;
	spin_lock_irqsave(&par->lock, flags);
	if (par->y0 >= par->y1) {
		par->y0 = y0;
		par->y1 = y1;
	} else {
		par->y0 = min(par->y0, y0);
		par->y1 = max(par->y1, y1);
	}
	spin_unlock_irqrestore(&par->lock, flags);
	wake_up_interruptible(&par->wait);
}

static void vfb_damage_range(struct fb_info *info, off_t off, size_t len)
{
	struct vfb_par *par = info->par;

	vfb_damage(info, off / par->stride, DIV_ROUND_UP(off + len, par->stride));
}

static void vfb_damage_area(struct fb_info *info, u32 x, u32 y, u32 w, u32 h)
{
	vfb_damage(info, y, y + h);
}

FB_GEN_DEFAULT_DEFERRED_SYSMEM_OPS(vfb, vfb_damage_range, vfb_damage_area)

/* The pages written through a mapping since the last run. */
static void vfb_deferred_io(struct fb_info *info, struct list_head *pagereflist)
{
	struct fb_deferred_io_pageref *ref;
	unsigned long lo = ULONG_MAX, hi = 0;

	list_for_each_entry(ref, pagereflist, list) {
		lo = min(lo, ref->offset);
		hi = max(hi, ref->offset + PAGE_SIZE);
	}
	if (lo < hi)
		vfb_damage_range(info, lo, hi - lo);
}

static void vfb_destroy(struct fb_info *info)
{
	fb_deferred_io_cleanup(info);
	vfree(info->screen_buffer);
	framebuffer_release(info);
	atomic_dec(&vfb_count);
}

/* Apps blank and unblank the panel as they start; a window has no backlight. */
static int vfb_blank(int blank, struct fb_info *info)
{
	return 0;
}

static const struct fb_ops vfb_ops = {
	.owner = THIS_MODULE,
	FB_DEFAULT_DEFERRED_OPS(vfb),
	.fb_blank = vfb_blank,
	.fb_destroy = vfb_destroy,
};

static struct fb_info *vfb_make(u32 w, u32 h)
{
	struct fb_info *info;
	struct vfb_par *par;
	u32 stride = w * 2, size = stride * h;

	info = framebuffer_alloc(sizeof(struct vfb_par), NULL);
	if (!info)
		return NULL;
	par = info->par;
	spin_lock_init(&par->lock);
	init_waitqueue_head(&par->wait);
	par->h = h;
	par->stride = stride;
	info->screen_buffer = vzalloc(PAGE_ALIGN(size));
	if (!info->screen_buffer) {
		framebuffer_release(info);
		return NULL;
	}
	info->screen_size = PAGE_ALIGN(size);
	info->fbops = &vfb_ops;
	info->flags = FBINFO_VIRTFB;
	strscpy(info->fix.id, "gh0st-vfb", sizeof(info->fix.id));
	info->fix.type = FB_TYPE_PACKED_PIXELS;
	info->fix.visual = FB_VISUAL_TRUECOLOR;
	info->fix.line_length = stride;
	info->fix.smem_len = PAGE_ALIGN(size);
	info->var.xres = w;
	info->var.yres = h;
	info->var.xres_virtual = w;
	info->var.yres_virtual = h;
	info->var.bits_per_pixel = 16;
	info->var.red = (struct fb_bitfield){ .offset = 11, .length = 5 };
	info->var.green = (struct fb_bitfield){ .offset = 5, .length = 6 };
	info->var.blue = (struct fb_bitfield){ .offset = 0, .length = 5 };
	info->var.activate = FB_ACTIVATE_NOW;
	info->var.height = -1;
	info->var.width = -1;
	par->defio.delay = HZ / 50;
	par->defio.deferred_io = vfb_deferred_io;
	info->fbdefio = &par->defio;
	if (fb_deferred_io_init(info)) {
		vfree(info->screen_buffer);
		framebuffer_release(info);
		return NULL;
	}
	return info;
}

/* The keys the device's keyboard sends: the main block, Sym, Fn. */
static struct input_dev *vfb_keyboard(void)
{
	struct input_dev *in = input_allocate_device();
	int i;

	if (!in)
		return NULL;
	in->name = "gh0st-vfb keyboard";
	in->phys = "gh0st-vfb/input0";
	in->id.bustype = BUS_VIRTUAL;
	__set_bit(EV_KEY, in->evbit);
	__set_bit(EV_REP, in->evbit);
	for (i = KEY_ESC; i < 256; i++)
		__set_bit(i, in->keybit);
	__set_bit(KEY_CD, in->keybit);
	__set_bit(KEY_DVD, in->keybit);
	__set_bit(KEY_FN, in->keybit);
	return in;
}

static int vfb_open(struct inode *inode, struct file *file)
{
	struct vfb_file *f;
	int ret;

	if (atomic_inc_return(&vfb_count) > VFB_MAX) {
		atomic_dec(&vfb_count);
		return -EBUSY;
	}
	f = kzalloc(sizeof(*f), GFP_KERNEL);
	if (!f) {
		atomic_dec(&vfb_count);
		return -ENOMEM;
	}
	f->info = vfb_make(VFB_W, VFB_H);
	if (!f->info) {
		ret = -ENOMEM;
		goto err_free;
	}
	ret = register_framebuffer(f->info);
	if (ret) {
		/* Never registered: nothing calls fb_destroy. */
		fb_deferred_io_cleanup(f->info);
		vfree(f->info->screen_buffer);
		framebuffer_release(f->info);
		goto err_free;
	}
	f->input = vfb_keyboard();
	if (!f->input) {
		ret = -ENOMEM;
		goto err_fb;
	}
	ret = input_register_device(f->input);
	if (ret) {
		input_free_device(f->input);
		goto err_fb;
	}
	file->private_data = f;
	return 0;

err_fb:
	/* fb_destroy frees it and drops the count. */
	unregister_framebuffer(f->info);
	kfree(f);
	return ret;
err_free:
	kfree(f);
	atomic_dec(&vfb_count);
	return ret;
}

static int vfb_release(struct inode *inode, struct file *file)
{
	struct vfb_file *f = file->private_data;

	input_unregister_device(f->input);
	unregister_framebuffer(f->info);
	kfree(f);
	return 0;
}

static bool vfb_pending(struct vfb_par *par)
{
	unsigned long flags;
	bool p;

	spin_lock_irqsave(&par->lock, flags);
	p = par->y0 < par->y1;
	spin_unlock_irqrestore(&par->lock, flags);
	return p;
}

static ssize_t vfb_read(struct file *file, char __user *buf, size_t len, loff_t *ppos)
{
	struct vfb_file *f = file->private_data;
	struct vfb_par *par = f->info->par;
	struct gh0st_vfb_damage d;
	unsigned long flags;
	int ret;

	if (len < sizeof(d))
		return -EINVAL;
	for (;;) {
		spin_lock_irqsave(&par->lock, flags);
		if (par->y0 < par->y1) {
			d.y0 = par->y0;
			d.y1 = par->y1;
			par->y0 = 0;
			par->y1 = 0;
			spin_unlock_irqrestore(&par->lock, flags);
			break;
		}
		spin_unlock_irqrestore(&par->lock, flags);
		if (file->f_flags & O_NONBLOCK)
			return -EAGAIN;
		ret = wait_event_interruptible(par->wait, vfb_pending(par));
		if (ret)
			return ret;
	}
	if (copy_to_user(buf, &d, sizeof(d)))
		return -EFAULT;
	return sizeof(d);
}

static ssize_t vfb_write(struct file *file, const char __user *buf, size_t len,
			 loff_t *ppos)
{
	struct vfb_file *f = file->private_data;
	struct gh0st_vfb_key k;
	size_t done = 0;

	while (len - done >= sizeof(k)) {
		if (copy_from_user(&k, buf + done, sizeof(k)))
			return done ? done : -EFAULT;
		if (k.type != EV_KEY || k.code > KEY_MAX ||
		    !test_bit(k.code, f->input->keybit) || k.value < 0 || k.value > 2)
			return done ? done : -EINVAL;
		input_event(f->input, EV_KEY, k.code, k.value);
		input_sync(f->input);
		done += sizeof(k);
	}
	return done ? done : -EINVAL;
}

static __poll_t vfb_poll(struct file *file, poll_table *wait)
{
	struct vfb_file *f = file->private_data;
	struct vfb_par *par = f->info->par;
	__poll_t mask = EPOLLOUT | EPOLLWRNORM;

	poll_wait(file, &par->wait, wait);
	if (vfb_pending(par))
		mask |= EPOLLIN | EPOLLRDNORM;
	return mask;
}

/* Swaps the pair's framebuffer for one of another size, before any app
 * can hold it. */
static long vfb_resize(struct vfb_file *f, void __user *arg)
{
	struct gh0st_vfb_size s;
	struct fb_info *info;
	int ret;

	if (f->told)
		return -EBUSY;
	if (copy_from_user(&s, arg, sizeof(s)))
		return -EFAULT;
	if (s.w < VFB_MIN || s.h < VFB_MIN || s.w > VFB_MAX_W || s.h > VFB_MAX_H)
		return -EINVAL;
	info = vfb_make(s.w, s.h);
	if (!info)
		return -ENOMEM;
	ret = register_framebuffer(info);
	if (ret) {
		fb_deferred_io_cleanup(info);
		vfree(info->screen_buffer);
		framebuffer_release(info);
		return ret;
	}
	/* The old one's fb_destroy drops a count this pair still holds. */
	atomic_inc(&vfb_count);
	unregister_framebuffer(f->info);
	f->info = info;
	return 0;
}

static long vfb_ioctl(struct file *file, unsigned int cmd, unsigned long arg)
{
	struct vfb_file *f = file->private_data;
	struct gh0st_vfb_info i = {};

	if (cmd == GH0ST_VFB_SIZE)
		return vfb_resize(f, (void __user *)arg);
	if (cmd != GH0ST_VFB_INFO)
		return -ENOTTY;
	f->told = true;
	i.fb = f->info->node;
	strscpy(i.input, dev_name(&f->input->dev), sizeof(i.input));
	if (copy_to_user((void __user *)arg, &i, sizeof(i)))
		return -EFAULT;
	return 0;
}

static const struct file_operations vfb_fops = {
	.owner = THIS_MODULE,
	.open = vfb_open,
	.release = vfb_release,
	.read = vfb_read,
	.write = vfb_write,
	.poll = vfb_poll,
	.unlocked_ioctl = vfb_ioctl,
	.compat_ioctl = compat_ptr_ioctl,
	.llseek = noop_llseek,
};

static struct miscdevice vfb_misc = {
	.minor = MISC_DYNAMIC_MINOR,
	.name = "gh0st-vfb",
	.fops = &vfb_fops,
	.mode = 0660,
};

module_misc_device(vfb_misc);

MODULE_DESCRIPTION("Virtual panels and keyboards for the Gh0st OS Desktop");
MODULE_LICENSE("GPL");
