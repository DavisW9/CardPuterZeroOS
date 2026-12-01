# Packaging

Apps ship as a `.deb`. M5's Store and Gh0st's Store install it with apt,
as root, after the user types their password.

## The tree

```
DEBIAN/control
usr/share/APPLaunch/applications/myapp.desktop
usr/share/APPLaunch/bin/myapp                 launcher script, 0755
usr/share/APPLaunch/apps/myapp/...            your code
usr/share/APPLaunch/share/images/myapp.png    the icon
```

Each starter's `build-deb.sh` builds this tree. An SDK app in Python
keeps the SDK in its code folder (`apps/myapp/vendor/gh0st_app`, with
`libgh0st_app.so.1`); one in C or C++ links it into the binary.

## `DEBIAN/control`

```
Package: myapp
Version: 1.0.0
Architecture: all
Maintainer: Your Name <you@example.com>
Depends: python3 (>= 3.11), python3-pil
Section: APPLaunch
Priority: optional
Homepage: https://github.com/you/myapp
Description: One line about the app
 A longer paragraph, each line starting with a space.
```

- `Architecture` is `all` for Python and scripts, `arm64` for compiled code
  and for a Python app that carries the SDK's library.
- Every dependency must be in Debian 13 (trixie) for arm64. If one is
  missing, Gh0st's Store refuses the install before it changes anything.
- Don't use the name of a Debian package or a name starting with
  `gh0st`. The Store asks the user before an app replaces a Debian package
  of its name, and a system update may later put that package back over
  your app.
- Need a Python library that Debian lacks? Ship it inside your app folder
  (a vendored copy) and add that folder to `sys.path`. Don't run `pip` at
  install time.

## Install scripts

`preinst`, `postinst`, `prerm` and `postrm` run as root on the user's
device. Keep them short and safe to run twice.

Fine:

- Add the device user to a group you need (`usermod -aG gpio "$user"`).
  New groups count from the user's next login, so a reboot may be needed.
- Create a system group for your helper's socket.
- `systemctl daemon-reload` and `systemctl enable --now` for a unit you
  ship.
- `udevadm control --reload-rules` for a udev rule you ship.
- `systemd-tmpfiles --create` for a tmpfiles file you ship.

Not fine:

- Swap files, `/etc/fstab`, `sysctl` changes, kernel modules.
- `pip install`, `curl`, `wget`, `git clone`: downloads at install time.
- Writing units or scripts into `/etc` from a script. Ship them in
  `/usr/lib/systemd/system/` inside the `.deb`, so apt removes them.
- Masking, disabling or editing services and files that aren't yours.
- Anything under `/root`, or a symlink from there.
- `debconf` answers for other packages.

`prerm` must stop and disable every unit you enabled.

## Need a privilege? Ship a helper

Gh0st gives no app root, and the user may run your app in a sandbox. If
the app needs raw sockets, monitor mode, a USB reset or similar, split it:

- **The app** runs as the user, draws, reads keys, and asks the helper.
- **The helper** is a small system service. It does only the privileged
  job, with only the capabilities that job needs, and listens on a Unix
  socket.

Rules for the helper:

- It is not root unless it must be. Use `DynamicUser=yes` and
  `AmbientCapabilities=` with only what you need.
- Start it by socket activation, so nothing runs until the app asks.
- Its socket is open to a group. Every app the user runs keeps the user's
  groups, so **any app can reach your socket.** Check every request. Offer
  a few fixed commands, never "run this".
- No network access for the helper unless the job needs it.

`/usr/lib/systemd/system/myapp-helper.socket`:

```ini
[Unit]
Description=myapp helper socket

[Socket]
ListenSequentialPacket=/run/myapp/helper.sock
SocketUser=root
SocketGroup=myapp
SocketMode=0660
DirectoryMode=0755

[Install]
WantedBy=sockets.target
```

`/usr/lib/systemd/system/myapp-helper.service`:

```ini
[Unit]
Description=myapp helper
Requires=myapp-helper.socket

[Service]
Type=simple
DynamicUser=yes
ExecStart=/usr/bin/python3 -I /usr/lib/myapp/helper.py
AmbientCapabilities=CAP_NET_ADMIN CAP_NET_RAW
CapabilityBoundingSet=CAP_NET_ADMIN CAP_NET_RAW
NoNewPrivileges=yes
ProtectSystem=strict
ProtectHome=yes
PrivateTmp=yes
PrivateDevices=yes
ProtectKernelTunables=yes
ProtectKernelModules=yes
ProtectControlGroups=yes
RestrictNamespaces=yes
RestrictSUIDSGID=yes
LockPersonality=yes
MemoryDenyWriteExecute=yes
RestrictAddressFamilies=AF_UNIX AF_NETLINK AF_PACKET
IPAddressDeny=any
```

`postinst`:

```sh
#!/bin/sh
set -e
getent group myapp >/dev/null || addgroup --system myapp
for user in $(getent passwd | awk -F: '$3 >= 1000 && $3 < 60000 {print $1}'); do
    usermod -aG myapp "$user" || true
done
if [ -d /run/systemd/system ]; then
    systemctl daemon-reload || true
    systemctl enable --now myapp-helper.socket || true
fi
exit 0
```

`prerm`:

```sh
#!/bin/sh
set -e
if [ "$1" = remove ] && [ -d /run/systemd/system ]; then
    systemctl disable --now myapp-helper.socket myapp-helper.service || true
fi
exit 0
```

Quartermaster's radio helper is a complete, real example
(`examples.md`).

## A service that runs all the time

A system service you install runs outside the sandbox and is never
paused. It costs RAM and battery all day on a 512 MB device. Prefer
socket activation, or start work only while your app is open. If the app
must work behind other apps, use `X-Gh0st-Background=true` and the shell
link instead (`link.md`).

## The Store

- M5's Store catalog is the source. Gh0st's Store mirrors and signs it,
  and lists every app in it.
- The `.deb` must match its catalog entry: package name, version, size
  and SHA-256. `Architecture` must be `arm64` or `all`.
- Ship one `.desktop` file. Gh0st's Store finds it in the deb's file list
  to tell which app the package is. Keep its name across versions.
- Before the install, the Store simulates it. It fails, with nothing
  changed, if a dependency is missing or if apt would remove another
  package.
- Screenshots: 320x170 PNG, under 2 MB each. Others are skipped. The
  Store shows icons at 48 px.
- Store text is shown in English.
