//! NOTICES.txt names every crate the SDK links into an app, and the Rust
//! starter carries the same file and the same device config as the repo.
//! The starter is copied alone, so it keeps copies, and they must not
//! drift.

use std::path::{Path, PathBuf};
use std::process::Command;

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(p: &Path) -> String {
    std::fs::read_to_string(p).unwrap_or_else(|e| panic!("{}: {e}", p.display()))
}

#[test]
fn every_linked_crate_has_a_notice() {
    let out = Command::new(env!("CARGO"))
        .args(["tree", "--offline", "--locked", "-p", "gh0st-app-c"])
        .args(["-e", "normal", "--target", "all", "--prefix", "none"])
        .args(["--format", "{p}"])
        .current_dir(repo())
        .output()
        .expect("run cargo tree");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let notices = read(&repo().join("crates/gh0st-app/NOTICES.txt"));
    let tree = String::from_utf8(out.stdout).expect("utf-8");
    let missing: Vec<&str> = tree
        .lines()
        // Ours carry the SDK's own notice, at the top.
        .filter(|l| !l.contains(" (/") && !l.contains("(*)") && !l.trim().is_empty())
        .filter_map(|l| l.split_whitespace().next())
        .filter(|name| !notices.contains(&format!("- {name} (")))
        .collect();
    assert!(
        missing.is_empty(),
        "add to crates/gh0st-app/NOTICES.txt: {missing:?}"
    );
}

#[test]
fn the_rust_starter_keeps_true_copies() {
    let starter = repo().join("skills/gh0st-app/starter/rust");
    assert_eq!(
        read(&starter.join("gh0st-app-NOTICES.txt")),
        read(&repo().join("crates/gh0st-app/NOTICES.txt")),
        "copy crates/gh0st-app/NOTICES.txt to the starter"
    );
    assert_eq!(
        read(&starter.join(".cargo/config.toml")),
        read(&repo().join(".cargo/config.toml")),
        "the starter's .cargo/config.toml is the repo's"
    );
}
