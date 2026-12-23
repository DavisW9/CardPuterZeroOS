//! The Settings path, with a fake password-checking helper.
use gh0st_app::testing::Driver;
use gh0st_core::{
    config::{Config, key},
    pin,
};
use gh0st_settings::{
    app::{Embed, Settings},
    model::PageId,
};
use std::os::unix::fs::PermissionsExt;

#[test]
fn lock_pin_requires_auth_and_matching_entries() {
    let dir = std::env::temp_dir().join(format!("gh0st-pin-settings-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let helper = dir.join("pkexec");
    std::fs::write(&helper, "#!/bin/sh\n[ \"$2\" = verify-password ] || exit 1\nread -r pw\n[ \"$pw\" = account-password ] && exit 0\nexit 11\n").unwrap();
    std::fs::set_permissions(&helper, std::fs::Permissions::from_mode(0o755)).unwrap();
    // This integration test runs alone in its process.
    unsafe {
        std::env::set_var(
            "PATH",
            format!("{}:{}", dir.display(), std::env::var("PATH").unwrap()),
        );
    }
    let config = std::env::temp_dir().join(format!(
        "gh0st-app-test-{}-0/config.json",
        std::process::id()
    ));
    let mut d = Driver::new(Settings::embedded(Embed {
        page: PageId::System,
        label: "System".into(),
        skip: false,
        done: false,
    }));
    d.jobs(5000).wait(100);
    d.keys(&"down\n".repeat(6)).keys("enter");
    assert!(d.dialog().is_some());
    d.keys("type wrong\nenter").jobs(2000);
    assert!(d.dialog().is_some(), "wrong password retries");
    assert!(Config::load(&config).lock_pin().is_none());
    d.keys("type account-password\nenter").jobs(2000);
    assert_eq!(d.dialog().map(|x| x.0), Some("New lock PIN"));
    d.keys("type 012345\nenter");
    assert_eq!(d.dialog().map(|x| x.0), Some("PIN again"));
    d.keys("type 012346\nenter");
    assert!(
        Config::load(&config).lock_pin().is_none(),
        "mismatched PIN is not saved"
    );
    d.keys("type 012345\nenter\ntype 012345\nenter");
    assert!(
        Config::load(&config)
            .lock_pin()
            .is_some_and(|r| pin::verify(r, b"012345"))
    );
    let secure = std::fs::read_to_string(gh0st_core::config::secure_path(&config)).unwrap();
    assert!(!secure.contains("012345"), "PIN is not plaintext");
    d.keys("up\nenter\ntype account-password\nenter").jobs(2000);
    assert!(
        Config::load(&config).get_str(key::LOCK_PIN).is_none(),
        "turn PIN off"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
