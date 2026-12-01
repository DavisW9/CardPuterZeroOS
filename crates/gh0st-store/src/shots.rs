//! Screenshots: fetched one at a time when the user asks, checked against
//! the about file's SHA-256 when it has one, and kept in a small cache in
//! ~/.cache. M5 pins none: those must be the screen's size.

use gh0st_app::gfx::image::png_size;
use gh0st_core::store;
use std::path::{Path, PathBuf};

/// A screenshot is the panel's size.
const SCREEN: (u32, u32) = (320, 170);

/// The cache holds this much; the oldest go first.
const KEEP_BYTES: u64 = 4 << 20;
/// A 320x170 PNG is far smaller; this stops a wrong file early.
const MAX_BYTES: &str = "2000000";

fn cache_home() -> PathBuf {
    if let Some(x) = std::env::var_os("XDG_CACHE_HOME") {
        return PathBuf::from(x);
    }
    let home = std::env::var_os("HOME").unwrap_or_else(|| "/tmp".into());
    PathBuf::from(home).join(".cache")
}

pub fn dir() -> PathBuf {
    cache_home().join("gh0st-store/shots")
}

/// M5's Store kept every deb it downloaded here.
pub fn old_store_cache() -> PathBuf {
    cache_home().join("cardputerzero-appstore")
}

/// The cache's name for a shot: its SHA-256, or one from its URL when it
/// has none.
pub fn key(sha256: &str, url: &str) -> String {
    if store::is_sha256(sha256) {
        sha256.to_string()
    } else {
        format!("url-{}", store::url_key(url))
    }
}

pub fn path(key: &str) -> PathBuf {
    dir().join(format!("{key}.png"))
}

pub fn cached(key: &str) -> Option<PathBuf> {
    let p = path(key);
    p.is_file().then_some(p)
}

/// A PNG of the screen's size, by its header: what M5 publishes.
pub fn screen_sized(file: &Path) -> bool {
    let mut head = [0u8; 24];
    std::fs::File::open(file)
        .and_then(|mut f| std::io::Read::read_exact(&mut f, &mut head))
        .is_ok()
        && png_size(&head) == Some(SCREEN)
}

/// The curl command that downloads `url` to `to`: HTTPS only, redirects
/// too, and no bigger than a screenshot can be.
pub fn fetch(url: &str, to: &Path) -> Vec<String> {
    [
        "curl",
        "-fsS",
        "--proto",
        "=https",
        "--proto-redir",
        "=https",
        "--max-time",
        "30",
        "--max-filesize",
        MAX_BYTES,
        "-o",
    ]
    .into_iter()
    .map(String::from)
    .chain([to.to_string_lossy().into_owned(), url.to_string()])
    .collect()
}

/// Keeps a download that checked out, then trims the cache.
pub fn keep(tmp: &Path, key: &str) -> bool {
    if std::fs::rename(tmp, path(key)).is_err() {
        let _ = std::fs::remove_file(tmp);
        return false;
    }
    prune(&dir(), KEEP_BYTES);
    true
}

/// Removes the oldest files until the folder holds `keep` bytes or less.
pub fn prune(dir: &Path, keep: u64) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    let mut files: Vec<(std::time::SystemTime, u64, PathBuf)> = rd
        .flatten()
        .filter_map(|e| {
            let m = e.metadata().ok().filter(|m| m.is_file())?;
            Some((m.modified().ok()?, m.len(), e.path()))
        })
        .collect();
    let mut total: u64 = files.iter().map(|f| f.1).sum();
    files.sort();
    for (_, len, p) in files {
        if total <= keep {
            break;
        }
        if std::fs::remove_file(&p).is_ok() {
            total -= len;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prune_drops_the_oldest_first() {
        let d = std::env::temp_dir().join(format!("gh0st-store-prune-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        for (i, name) in ["a", "b", "c"].iter().enumerate() {
            let p = d.join(name);
            std::fs::write(&p, vec![0u8; 100]).unwrap();
            let t =
                std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1000 + i as u64);
            std::fs::File::options()
                .write(true)
                .open(&p)
                .unwrap()
                .set_modified(t)
                .unwrap();
        }
        prune(&d, 150);
        assert!(!d.join("a").exists() && !d.join("b").exists());
        assert!(d.join("c").exists());
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn a_shot_without_a_hash_is_cached_by_its_url() {
        let sha = "e".repeat(64);
        assert_eq!(key(&sha, "https://x/1.png"), sha);
        let a = key("-", "https://x/1.png");
        assert!(a.starts_with("url-") && a.len() == 20, "{a}");
        assert_ne!(a, key("-", "https://x/2.png"));
    }

    #[test]
    fn only_a_screen_sized_png_passes() {
        let d = std::env::temp_dir().join(format!("gh0st-store-sized-{}", std::process::id()));
        let mut head = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
        head.extend(320u32.to_be_bytes());
        head.extend(170u32.to_be_bytes());
        std::fs::write(&d, &head).unwrap();
        assert!(screen_sized(&d));
        head[23] = 171;
        std::fs::write(&d, &head).unwrap();
        assert!(!screen_sized(&d));
        std::fs::write(&d, b"short").unwrap();
        assert!(!screen_sized(&d));
        std::fs::remove_file(&d).unwrap();
    }

    #[test]
    fn fetch_allows_only_https() {
        let argv = fetch("https://x/1.png", Path::new("/tmp/t"));
        let s = argv.join(" ");
        assert!(s.contains("--proto =https --proto-redir =https"));
        assert!(s.ends_with("-o /tmp/t https://x/1.png"));
    }
}
