//! A board's pictures (2.3, plan c825eb544a, docs/BOARD.md): what a section
//! looks like, kept so a window need not draw it live to show it.
//!
//! A board cost its window memory by its size: every section was live HTML,
//! on screen or not, at any zoom. Now a section is live only on screen and
//! up close, and otherwise a picture -- at full, half, quarter and eighth
//! size, the window loading the smallest that covers it.
//!
//! **The key.** A picture is named by everything it was drawn from: the
//! frame's hash, the board's shared CSS, the tokens, the size the agent
//! gave, and its live numbers (`key`). Any of them changes and the key does,
//! so a picture is never stale and is never checked for it.
//!
//! **Who makes one.** The daemon has no browser. A window draws the section
//! (ui/board-frame.js, `shot`) and posts the PNGs back on the capability;
//! the daemon takes only a key it computed itself for that board, only a
//! PNG, only so big.
//!
//! **A cache, not a document.** The files are in the data folder,
//! `board-pics/<key>-<level>.png` and `<key>.h` (the section's measured
//! height, written last: its presence says the picture is whole). They are
//! made from the frames, which are untouched: past `CAP` the oldest go, and
//! a picture that went is drawn again the next time its section is seen.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// The folder, under the data folder.
pub const DIR: &str = "board-pics";
/// The sizes a picture is kept at: 1 over each. The eighth is for a board
/// seen from far off, where hundreds of sections are on screen at once and
/// a quarter of each would be most of what the window holds.
pub const LEVELS: [u8; 4] = [1, 2, 4, 8];
/// The pictures one request may ask for (`pack`).
pub const MAX_PACK: usize = 64;
/// The largest picture taken, in bytes.
pub const MAX_BYTES: usize = 8 * 1024 * 1024;
/// What the pictures may take on disk; past it the oldest go.
pub const CAP: u64 = 500 * 1024 * 1024;
const PNG: &[u8] = b"\x89PNG\r\n\x1a\n";

/// What a section's picture is named by: 32 hex of everything it is drawn
/// from. `live` is the section's numbers as JSON, empty for none.
pub fn key(hash: &str, css: &str, vars: &[(String, String)], w: u32, h: u32, live: &str) -> String {
    let mut k = blake3::Hasher::new();
    k.update(b"snyvi board picture 1\n");
    for part in [hash, css, live] {
        k.update(&(part.len() as u64).to_le_bytes());
        k.update(part.as_bytes());
    }
    for (n, v) in vars {
        k.update(format!("{}:{n}={v};", n.len()).as_bytes());
    }
    k.update(format!("\n{w}x{h}").as_bytes());
    k.finalize().to_hex()[..32].to_string()
}

/// A key as `key` makes one: nothing else is ever joined to a path.
pub fn valid_key(k: &str) -> bool {
    k.len() == 32
        && k.bytes()
            .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
}

pub fn valid_level(l: u8) -> bool {
    LEVELS.contains(&l)
}

fn file(dir: &Path, key: &str, level: u8) -> PathBuf {
    dir.join(format!("{key}-{level}.png"))
}

fn height_file(dir: &Path, key: &str) -> PathBuf {
    dir.join(format!("{key}.h"))
}

/// The measured height of the section a whole picture was taken of; None
/// when there is no picture, or not all of it yet.
pub fn height(dir: &Path, key: &str) -> Option<u32> {
    if !valid_key(key) {
        return None;
    }
    let h: u32 = std::fs::read_to_string(height_file(dir, key))
        .ok()?
        .trim()
        .parse()
        .ok()?;
    (h > 0 && h <= crate::board::MAX_SIDE).then_some(h)
}

/// One size of a picture. A read is a use: a picture not touched for a day
/// is marked used now, so the oldest out is the one longest unseen.
pub fn read(dir: &Path, key: &str, level: u8) -> Option<Vec<u8>> {
    if !valid_key(key) || !valid_level(level) {
        return None;
    }
    let path = file(dir, key, level);
    let bytes = std::fs::read(&path).ok()?;
    let day = std::time::Duration::from_secs(24 * 3600);
    let old = std::fs::metadata(&path)
        .and_then(|m| m.modified())
        .is_ok_and(|at| at.elapsed().is_ok_and(|d| d > day));
    if old {
        if let Ok(f) = std::fs::File::options().write(true).open(&path) {
            let _ = f.set_modified(std::time::SystemTime::now());
        }
    }
    Some(bytes)
}

/// Several pictures of one size as one answer: for each key in turn, its
/// length as four bytes, big end first, then its bytes; a length of 0 for a
/// picture that is not kept. A board seen whole asks for hundreds, and a
/// request each was most of the time it took to show. The second value says
/// whether every one was there, which is when the answer never changes.
pub fn pack(dir: &Path, keys: &[&str], level: u8) -> (Vec<u8>, bool) {
    let mut out = Vec::new();
    let mut all = true;
    for k in keys.iter().take(MAX_PACK) {
        let png = read(dir, k, level).unwrap_or_default();
        all &= !png.is_empty();
        out.extend_from_slice(&(png.len() as u32).to_be_bytes());
        out.extend_from_slice(&png);
    }
    (out, all)
}

/// The bytes on disk, counted once at the first write and kept since.
static TOTAL: AtomicU64 = AtomicU64::new(u64::MAX);

fn total(dir: &Path) -> u64 {
    let t = TOTAL.load(Ordering::Relaxed);
    if t != u64::MAX {
        return t;
    }
    let sum = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| e.metadata().ok())
        .map(|m| m.len())
        .sum();
    TOTAL.store(sum, Ordering::Relaxed);
    sum
}

/// Keep one size of a picture; with `h`, the section's measured height, the
/// picture is whole. Refuses what is not a PNG, or too big. The caller has
/// checked that the key is one of the board's own.
pub fn write(dir: &Path, key: &str, level: u8, png: &[u8], h: Option<u32>) -> anyhow::Result<()> {
    if !valid_key(key) || !valid_level(level) {
        anyhow::bail!("not a picture's name");
    }
    if png.len() > MAX_BYTES || png.len() < PNG.len() || !png.starts_with(PNG) {
        anyhow::bail!(
            "a picture is a PNG of at most {} MB",
            MAX_BYTES / (1024 * 1024)
        );
    }
    if h.is_some_and(|h| h == 0 || h > crate::board::MAX_SIDE) {
        anyhow::bail!("a section is 1 to {} px tall", crate::board::MAX_SIDE);
    }
    std::fs::create_dir_all(dir)?;
    let before = total(dir);
    let path = file(dir, key, level);
    let was = std::fs::metadata(&path).map_or(0, |m| m.len());
    let tmp = dir.join(format!(".{key}-{level}.tmp"));
    std::fs::write(&tmp, png)?;
    std::fs::rename(&tmp, &path)?;
    let mut now = before.saturating_sub(was) + png.len() as u64;
    if let Some(h) = h {
        std::fs::write(height_file(dir, key), h.to_string())?;
        now += 4;
    }
    TOTAL.store(now, Ordering::Relaxed);
    if now > CAP {
        prune(dir, CAP);
    }
    Ok(())
}

/// Take the oldest pictures out until the folder is a tenth under `cap`. A
/// picture's height goes first, so one half gone is one not there.
pub fn prune(dir: &Path, cap: u64) {
    let mut files: Vec<(std::time::SystemTime, u64, PathBuf)> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let m = e.metadata().ok()?;
            m.is_file().then(|| (m.modified().ok(), m.len(), e.path()))
        })
        .filter_map(|(at, len, p)| Some((at?, len, p)))
        .collect();
    let mut sum: u64 = files.iter().map(|f| f.1).sum();
    if sum > cap {
        files.sort();
        let goal = cap - cap / 10;
        for (_, len, path) in &files {
            if sum <= goal {
                break;
            }
            if path.extension().is_some_and(|e| e == "png") {
                if let Some(key) = path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .and_then(|n| n.split('-').next())
                {
                    let _ = std::fs::remove_file(height_file(dir, key));
                }
            }
            if std::fs::remove_file(path).is_ok() {
                sum = sum.saturating_sub(*len);
            }
        }
    }
    TOTAL.store(sum, Ordering::Relaxed);
}

/// Bytes as base64, for the one place a picture travels in JSON: an agent's
/// `frame_look` answered from the picture kept.
pub fn base64(bytes: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for c in bytes.chunks(3) {
        let n = (u32::from(c[0]) << 16)
            | (u32::from(*c.get(1).unwrap_or(&0)) << 8)
            | u32::from(*c.get(2).unwrap_or(&0));
        out.push(T[(n >> 18) as usize & 63] as char);
        out.push(T[(n >> 12) as usize & 63] as char);
        out.push(if c.len() > 1 {
            T[(n >> 6) as usize & 63] as char
        } else {
            '='
        });
        out.push(if c.len() > 2 {
            T[n as usize & 63] as char
        } else {
            '='
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("snyvi-pic-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    fn png(n: usize) -> Vec<u8> {
        let mut v = PNG.to_vec();
        v.resize(n.max(PNG.len()), 7);
        v
    }

    #[test]
    fn a_key_moves_with_everything_a_picture_is_drawn_from() {
        let vars = vec![("--ink".to_string(), "#111".to_string())];
        let k = key("abc", "p{}", &vars, 390, 0, "");
        assert!(valid_key(&k));
        assert_eq!(k, key("abc", "p{}", &vars, 390, 0, ""));
        assert_ne!(k, key("abd", "p{}", &vars, 390, 0, ""));
        assert_ne!(k, key("abc", "p{ }", &vars, 390, 0, ""));
        assert_ne!(k, key("abc", "p{}", &[], 390, 0, ""));
        assert_ne!(k, key("abc", "p{}", &vars, 391, 0, ""));
        assert_ne!(k, key("abc", "p{}", &vars, 390, 844, ""));
        assert_ne!(k, key("abc", "p{}", &vars, 390, 0, "{\"n\":1}"));
        // What is in the hash cannot pass for what is in the CSS.
        assert_ne!(key("ab", "c", &[], 1, 0, ""), key("a", "bc", &[], 1, 0, ""));
    }

    #[test]
    fn only_a_png_under_a_real_name_is_kept_and_whole_only_with_its_height() {
        let d = tmp("keep");
        let k = key("abc", "", &[], 390, 0, "");
        assert!(write(&d, "../x", 1, &png(64), None).is_err());
        assert!(write(&d, &k, 3, &png(64), None).is_err());
        assert!(write(&d, &k, 16, &png(64), None).is_err());
        assert!(write(&d, &k, 1, b"<svg/>not a png", None).is_err());
        assert!(write(&d, &k, 1, &png(MAX_BYTES + 1), None).is_err());
        assert!(write(&d, &k, 1, &png(64), Some(0)).is_err());
        assert!(!d.join(format!("{k}-1.png")).exists());
        write(&d, &k, 4, &png(64), None).unwrap();
        assert_eq!(height(&d, &k), None, "not whole until its height is said");
        write(&d, &k, 1, &png(128), Some(844)).unwrap();
        assert_eq!(height(&d, &k), Some(844));
        assert_eq!(read(&d, &k, 1).unwrap().len(), 128);
        assert_eq!(read(&d, &k, 4).unwrap().len(), 64);
        assert!(read(&d, &k, 2).is_none());
        // Packed: each in turn behind its length, 0 for one not kept.
        let other = key("zzz", "", &[], 390, 0, "");
        let (p, all) = pack(&d, &[&k, &other, "../x"], 4);
        assert!(!all);
        assert_eq!(&p[..4], &64u32.to_be_bytes());
        assert_eq!(p.len(), 4 + 64 + 4 + 4);
        assert_eq!(&p[68..], &[0u8; 8]);
        assert!(pack(&d, &[&k], 1).1);
        assert!(read(&d, "../../etc/passwd", 1).is_none());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn past_the_cap_the_oldest_go_and_take_their_height() {
        let d = tmp("prune");
        std::fs::create_dir_all(&d).unwrap();
        let keys: Vec<String> = (0..4)
            .map(|i| key(&i.to_string(), "", &[], 1, 0, ""))
            .collect();
        for (i, k) in keys.iter().enumerate() {
            let p = d.join(format!("{k}-1.png"));
            std::fs::write(&p, png(1000)).unwrap();
            std::fs::write(d.join(format!("{k}.h")), "10").unwrap();
            let at = std::time::SystemTime::now()
                - std::time::Duration::from_secs(3600 * (10 - i as u64));
            for f in [p, d.join(format!("{k}.h"))] {
                std::fs::File::options()
                    .write(true)
                    .open(f)
                    .unwrap()
                    .set_modified(at)
                    .unwrap();
            }
        }
        prune(&d, 2500);
        assert_eq!(height(&d, &keys[0]), None);
        assert_eq!(height(&d, &keys[1]), None);
        assert_eq!(height(&d, &keys[3]), Some(10));
        assert!(read(&d, &keys[3], 1).is_some());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn base64_is_the_standard_one() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
        assert!(base64(PNG).starts_with("iVBORw0KGgo"));
    }
}
