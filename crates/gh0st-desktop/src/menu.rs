//! The desktop's root menu: a right click on the background, or Alt+Space.
//! It lists the apps that come with the desktop and are installed.

use std::path::Path;

#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub label: &'static str,
    /// Its desktop id's stem: its sandbox's and cgroup's name, and the key
    /// its switches in config.json go under.
    pub id: &'static str,
    /// The program to run, an absolute path checked before listing.
    pub program: &'static str,
    pub args: &'static [&'static str],
}

/// The preinstalled apps, in menu order.
pub const APPS: &[Entry] = &[
    Entry {
        label: "Terminal",
        id: "foot",
        program: "/usr/bin/foot",
        args: &[],
    },
    Entry {
        label: "Files",
        id: "pcmanfm",
        program: "/usr/bin/pcmanfm",
        args: &[],
    },
    Entry {
        label: "Browser",
        id: "netsurf-gtk",
        program: "/usr/bin/netsurf-gtk",
        args: &[],
    },
    Entry {
        label: "Text editor",
        id: "org.xfce.mousepad",
        program: "/usr/bin/mousepad",
        args: &[],
    },
    Entry {
        label: "Word processor",
        id: "abiword",
        program: "/usr/bin/abiword",
        args: &[],
    },
    Entry {
        label: "Spreadsheet",
        id: "org.gnumeric.gnumeric",
        program: "/usr/bin/gnumeric",
        args: &[],
    },
    Entry {
        label: "Media player",
        id: "mpv",
        program: "/usr/bin/mpv",
        // The VPU decodes H.264; `auto-copy` never picks it. Under a pixman
        // compositor GL would be llvmpipe, so draw through shared memory.
        args: &[
            "--player-operation-mode=pseudo-gui",
            "--hwdec=v4l2m2m-copy",
            "--vo=wlshm",
        ],
    },
];

/// The entries whose program is there.
pub fn installed(root: &Path) -> Vec<Entry> {
    APPS.iter()
        .filter(|e| root.join(e.program.trim_start_matches('/')).is_file())
        .cloned()
        .collect()
}

/// Text for an XML attribute.
pub fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// The program labwc runs for an app: `gh0st-desktop launch ID`.
pub const SELF: &str = "/usr/bin/gh0st-desktop";

pub fn launch_command(id: &str) -> String {
    format!("{SELF} launch {id}")
}

/// labwc's menu.xml. Closing the desktop is the last item.
pub fn xml(apps: &[Entry]) -> String {
    let mut items = String::new();
    for e in apps {
        // Through us, so the app gets its sandbox and its cgroup.
        let cmd = launch_command(e.id);
        items.push_str(&format!(
            "    <item label=\"{}\"><action name=\"Execute\" command=\"{}\" /></item>\n",
            escape(e.label),
            escape(&cmd)
        ));
    }
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!-- Written by gh0st-desktop at each start. -->
<openbox_menu>
  <menu id="root-menu" label="Apps">
{items}    <separator />
    <item label="Close desktop"><action name="Exit" /></item>
  </menu>
</openbox_menu>
"#
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_only_installed_programs() {
        let root = std::env::temp_dir().join(format!("gh0st-desktop-menu-{}", std::process::id()));
        std::fs::create_dir_all(root.join("usr/bin")).expect("mkdir");
        std::fs::write(root.join("usr/bin/foot"), "").expect("write");
        let got = installed(&root);
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].label, "Terminal");
        std::fs::remove_dir_all(&root).expect("cleanup");
    }

    #[test]
    fn xml_escapes_and_ends_with_close() {
        let e = Entry {
            label: "A & B",
            id: "ab",
            program: "/usr/bin/x",
            args: &[],
        };
        let x = xml(&[e]);
        assert!(x.contains("label=\"A &amp; B\""));
        assert!(x.contains("command=\"/usr/bin/gh0st-desktop launch ab\""));
        let close = x.find("Close desktop").expect("close item");
        assert!(x.find("A &amp; B").expect("item") < close);
    }
}
