//! Apps the user took out of the sandbox (docs/isolation.md). The list is
//! root's: only `gh0st-helper isolation`, behind the password, changes it,
//! so a program of the user outside a sandbox can't take an app out. The
//! Store's engine drops an app's line when it removes the app.

use std::os::unix::fs::MetadataExt;
use std::path::Path;

/// One app's desktop file stem a line; `#` starts a comment.
pub const LIST: &str = "/etc/gh0st/unsandboxed";

/// A stem as desktop files are named: no path, no space, no newline.
pub fn is_stem(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 100
        && !s.starts_with('.')
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._+-".contains(&b))
}

pub fn parse(text: &str) -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    for l in text.lines() {
        let l = l.trim();
        if is_stem(l) && !v.iter().any(|x| x == l) {
            v.push(l.to_string());
        }
    }
    v
}

pub fn text(stems: &[String]) -> String {
    let mut s = String::from("# Apps outside the sandbox: Settings > Apps > Isolation.\n");
    for st in stems.iter().filter(|s| is_stem(s)) {
        s.push_str(st);
        s.push('\n');
    }
    s
}

/// Root's, and writable by root alone.
pub fn root_only(m: &std::fs::Metadata) -> bool {
    root_only_ids(m.uid(), m.mode())
}

fn root_only_ids(uid: u32, mode: u32) -> bool {
    uid == 0 && mode & 0o022 == 0
}

fn root_only_path(p: &Path) -> bool {
    std::fs::symlink_metadata(p).is_ok_and(|m| !m.file_type().is_symlink() && root_only(&m))
}

/// The stems at `path`: none unless the file and its folder are root's
/// alone.
pub fn load(path: &Path) -> Vec<String> {
    let dir_ok = path.parent().is_some_and(root_only_path);
    if !dir_ok || !root_only_path(path) {
        return Vec::new();
    }
    std::fs::read_to_string(path)
        .map(|t| parse(&t))
        .unwrap_or_default()
}

/// Whether the user took app `stem` out of the sandbox.
pub fn listed(stem: &str) -> bool {
    load(Path::new(LIST)).iter().any(|s| s == stem)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn root_alone_writes_it() {
        assert!(root_only_ids(0, 0o644));
        assert!(!root_only_ids(0, 0o664), "a group writes");
        assert!(!root_only_ids(0, 0o666), "anyone writes");
        assert!(!root_only_ids(1000, 0o644), "the user's");
    }

    #[test]
    fn the_list_reads_stems_only() {
        let t = "# c\nraspyjack\n../etc/passwd\nwith space\nclawputer\nraspyjack\n.hidden\n";
        assert_eq!(parse(t), ["raspyjack", "clawputer"]);
        assert_eq!(parse(&text(&["a".into(), "b c".into()])), ["a"]);
    }

    #[test]
    fn a_list_the_user_can_write_counts_for_nothing() {
        let dir = std::env::temp_dir().join(format!("gh0st-unsandboxed-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("list");
        std::fs::write(&f, "rooty\n").unwrap();
        // Ours, not root's: a test never runs as root.
        assert!(load(&f).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
