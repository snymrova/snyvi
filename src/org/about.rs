//! What an organization is about, in the reader's words: one Markdown file,
//! `about.md`, in its folder (`Org::root`). The reader writes it in snyvi or
//! in any editor; a new session on one of its desks is handed its first
//! words (`brief`) and where the file is. An agent has no tool that writes
//! it.

use super::refuse;
use anyhow::{Context, Result};
use std::path::{Path, PathBuf};

/// How large it is, at most: a page, not a file store.
pub const BYTES: usize = 64 * 1024;
/// How many words of it a session is handed.
const BRIEF_WORDS: usize = 120;

pub fn file(root: &str) -> PathBuf {
    Path::new(root).join("about.md")
}

/// The file's head, when it has one, and its words. Through 2.5 the file was
/// a record with a head of its own (`---`): it is kept as it was, and only
/// the words are shown and changed.
fn split(text: &str) -> (&str, &str) {
    let Some(rest) = text.strip_prefix("---\n") else {
        return ("", text);
    };
    match rest.find("\n---\n") {
        Some(i) => text.split_at(4 + i + 5),
        None => ("", text),
    }
}

/// Its words, empty when there is no file.
pub fn read(root: &str) -> Result<String> {
    let at = file(root);
    match std::fs::read_to_string(&at) {
        Ok(t) => Ok(split(&t).1.trim_start().to_string()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        Err(e) => Err(e).with_context(|| format!("reading {}", at.display())),
    }
}

/// Write its words. `was` is what the reader was shown: a file changed since
/// then, in an editor or another window, is not written over.
pub fn write(root: &str, words: &str, was: &str) -> Result<()> {
    if words.len() > BYTES {
        return refuse("that is more than 64 KB; keep About to a page");
    }
    // The file ends in one newline, whatever was typed at the end.
    if read(root)?.trim_end() != was.trim_end() {
        return refuse("the file changed since you opened it; open it again to see it");
    }
    let at = file(root);
    let old = std::fs::read_to_string(&at).unwrap_or_default();
    std::fs::create_dir_all(root).with_context(|| format!("making {root}"))?;
    let new = at.with_extension("md.new");
    std::fs::write(&new, format!("{}{}\n", split(&old).0, words.trim_end()))
        .and_then(|()| std::fs::rename(&new, &at))
        .with_context(|| format!("writing {}", at.display()))
}

/// Its first words, for a new session: a line a heading, and where the rest
/// is. `None` while it is empty, which is said to nobody.
pub fn brief(root: &str) -> Option<String> {
    let text = read(root).ok()?;
    let mut left = BRIEF_WORDS;
    let mut out: Vec<String> = Vec::new();
    let mut cut = false;
    for l in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
        let words: Vec<&str> = l.trim_start_matches('#').split_whitespace().collect();
        let head = l.starts_with('#');
        cut |= words.len() > left;
        let said = words[..words.len().min(left)].join(" ");
        left -= words.len().min(left);
        if !said.is_empty() {
            out.push(if head { format!("{said}:") } else { said });
        }
    }
    if out.is_empty() {
        return None;
    }
    if cut {
        out.push(format!("… (the rest is in {})", file(root).display()));
    }
    Some(out.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::tempdir::Dir;

    #[test]
    fn it_is_a_plain_file_that_keeps_its_old_head() {
        let d = Dir::new("snyvi-org-about");
        let root = d.path.join("org").to_string_lossy().into_owned();
        assert_eq!(read(&root).unwrap(), "");
        assert_eq!(brief(&root), None, "nothing is said of an empty one");

        write(&root, "# Prices\nGroup 4000 a month.\n", "").unwrap();
        let text = read(&root).unwrap();
        assert_eq!(text, "# Prices\nGroup 4000 a month.\n");
        assert_eq!(brief(&root).unwrap(), "Prices:\nGroup 4000 a month.");

        // Changed under the reader: refused, and the file is as it was.
        let e = write(&root, "mine", "an older text").unwrap_err();
        assert!(e.to_string().contains("changed since"), "{e}");
        assert_eq!(read(&root).unwrap(), text);

        // A record's head from before 2.6 stays in the file, out of sight.
        std::fs::write(file(&root), "---\nkind: about\n---\n\nWe build.\n").unwrap();
        assert_eq!(read(&root).unwrap(), "We build.\n");
        write(&root, "We ship.", "We build.\n").unwrap();
        let raw = std::fs::read_to_string(file(&root)).unwrap();
        assert_eq!(raw, "---\nkind: about\n---\nWe ship.\n");
    }

    #[test]
    fn a_long_one_is_cut_and_says_where_the_rest_is() {
        let d = Dir::new("snyvi-org-about-long");
        let root = d.path.to_string_lossy().into_owned();
        write(&root, &"word ".repeat(300), "").unwrap();
        let said = brief(&root).unwrap();
        assert!(
            said.contains("the rest is in") && said.ends_with("about.md)"),
            "{said}"
        );
        assert_eq!(said.matches("word").count(), BRIEF_WORDS);
    }
}
