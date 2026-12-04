//! Settings > Apps > an app > Folder: a new folder typed, or a pick from
//! the folders there are, lands in the config and goes back to the app's page.

use gh0st_app::testing::Driver;
use gh0st_core::apps;
use gh0st_core::config::Config;
use gh0st_settings::app::{Embed, Settings};
use gh0st_settings::model::PageId;

mod common;
use common::stub_tools;

#[test]
fn a_folder_picked_or_typed_is_saved_and_the_app_s_page_comes_back() {
    stub_tools();
    let dir = std::env::temp_dir().join(format!("gh0st-settings-folder-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("ours")).unwrap();
    std::fs::create_dir_all(dir.join("stock")).unwrap();
    for name in ["alpha", "beta"] {
        std::fs::write(
            dir.join("ours").join(format!("{name}.desktop")),
            format!("[Desktop Entry]\nType=Application\nName={name}\nExec=/bin/sh -c {name}\n"),
        )
        .unwrap();
    }
    // SAFETY: this test binary runs this one test, before any thread reads
    // the environment.
    unsafe {
        std::env::set_var("GH0ST_APPS_OURS", dir.join("ours"));
        std::env::set_var("GH0ST_APPS_STOCK", dir.join("stock"));
        std::env::set_var("GH0ST_ICON_ROOT", dir.join("icons"));
    }
    let mut d = Driver::new(Settings::embedded(Embed {
        page: PageId::App("alpha.desktop".into()),
        label: "Apps".into(),
        skip: false,
        done: false,
    }));
    d.wait(5_000);
    let path = d.home().with_file_name("config.json");
    let folder = |f: &str| apps::folder(&Config::load(&path), f);
    // Beta sits in Tools, as home's menu would leave it.
    Config::update(&path, |c| {
        c.set_str(&apps::folder_key("beta.desktop"), "Tools")
    })
    .unwrap();
    // Folder is the app page's fifth row. The page opens on the folder in
    // use: No folder, Tools, New folder….
    d.keys("down\ndown\ndown\ndown\nenter\ndown\nenter");
    assert_eq!(folder("alpha.desktop"), "Tools", "picked from the list");
    assert_eq!(d.title(), "alpha", "back on the app's page");
    // Now on Tools: down twice is New folder….
    d.keys("enter\ndown\nenter\ntype Media\nenter");
    assert_eq!(folder("alpha.desktop"), "Media", "typed");
    assert_eq!(d.title(), "alpha");
    // No folder, Media, Tools, New folder…, on Media.
    d.keys("enter\nup\nenter");
    assert_eq!(folder("alpha.desktop"), "", "No folder takes it out");
    let _ = std::fs::remove_dir_all(&dir);
}
