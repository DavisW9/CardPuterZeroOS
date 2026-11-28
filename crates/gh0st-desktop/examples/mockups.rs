//! The Desktop app's screens over a fake TV, into mockups/desktop. Run from
//! the workspace root:
//!
//!     cargo run -p gh0st-desktop --example mockups

use gh0st_app::Options;
use gh0st_app::testing::Driver;
use gh0st_desktop::app::App;
use gh0st_desktop::fake::Fake;
use gh0st_desktop::menu::APPS;
use std::path::{Path, PathBuf};

const WINDOWS: &[(&str, &str)] = &[
    ("foot", "lol@zero: ~/projects"),
    ("org.xfce.mousepad", "notes.md - Mousepad"),
    ("netsurf-gtk", "Raspberry Pi - Wikipedia"),
    ("abiword", "Letter.odt - AbiWord"),
];

struct Scene {
    name: &'static str,
    keys: &'static str,
    make: fn() -> App,
}

fn app(tv: Fake) -> App {
    App::with_apps(Box::new(tv), APPS.to_vec())
}

const SCENES: &[Scene] = &[
    Scene {
        name: "01-unplugged",
        keys: "",
        make: || app(Fake::unplugged()),
    },
    Scene {
        name: "02-off",
        keys: "",
        make: || app(Fake::new()),
    },
    Scene {
        name: "03-failed",
        keys: "",
        make: || {
            let mut f = Fake::new();
            f.error = Some("The desktop didn't start: no display".into());
            app(f)
        },
    },
    Scene {
        name: "04-windows",
        keys: "",
        make: || app(Fake::running(WINDOWS)),
    },
    Scene {
        name: "05-no-windows",
        keys: "",
        make: || app(Fake::running(&[])),
    },
    Scene {
        name: "06-menu",
        keys: "8",
        make: || app(Fake::running(WINDOWS)),
    },
    Scene {
        name: "07-apps",
        keys: "",
        make: || app(Fake::running(WINDOWS)).showing_apps(),
    },
    Scene {
        name: "08-keys-on-tv",
        keys: "",
        make: || app(Fake::running(WINDOWS)).showing_tv(false),
    },
    Scene {
        name: "09-mouse-on-tv",
        keys: "",
        make: || app(Fake::running(WINDOWS)).showing_tv(true),
    },
];

fn each_scene(mut each: impl FnMut(&str, &mut Driver)) {
    for s in SCENES {
        let mut d = Driver::with((s.make)(), Options { closable: false });
        d.wait(50);
        for step in s.keys.split('\n').filter(|k| !k.is_empty()) {
            d.keys(step);
            d.wait(50);
        }
        d.wait(100);
        each(s.name, &mut d);
    }
}

fn save(d: &mut Driver, out: &Path, name: &str) {
    d.save(&out.join(format!("{name}.png"))).expect("png");
}

fn main() {
    let out = PathBuf::from("mockups/desktop");
    std::fs::create_dir_all(&out).expect("mockups dir");
    each_scene(|name, d| save(d, &out, name));
    println!("wrote {}", out.display());
}

/// The mockups are the fixtures: every scene, in every palette, under the
/// design lint.
#[test]
fn every_scene_keeps_the_design_rules() {
    let mut found = Vec::new();
    each_scene(|name, d| {
        for p in gh0st_app::gfx::theme::PALETTES {
            d.palette(p.name);
            found.extend(
                d.lint()
                    .into_iter()
                    .map(|f| format!("{name} {}: {f}", p.name)),
            );
        }
    });
    assert!(found.is_empty(), "{found:#?}");
}
