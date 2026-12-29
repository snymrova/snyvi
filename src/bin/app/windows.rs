//! Which windows there are, and which organization each one shows (2.7).
//!
//! A window is one organization's: its desks, its Today. This is the list the
//! program keeps of them, and every "which window?" is asked here: where a
//! link goes, whether an organization is open already, what is opened again at
//! the next start. It knows nothing of Tauri, so all of it is tested without a
//! display; `app.rs` does what it says.

use serde::{Deserialize, Serialize};

/// The label of the one window there was before 2.7. Its place and size are
/// saved under it, so the first window keeps it.
pub const FIRST: &str = "main";

/// As many windows as there can be. Each is a page of its own, over 100 MB.
pub const MOST: usize = 8;

/// The query keys a link carries: `org` says which organization a new window
/// is on and is the page's to read; `to` says whose window a link belongs in,
/// and is taken off here (`src/desktop.rs` writes it).
pub const ORG_KEY: &str = "org";
pub const TO_KEY: &str = "to";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Win {
    pub label: String,
    /// The organization it shows; none until its page has said.
    #[serde(default)]
    pub org: Option<i64>,
    #[serde(default)]
    pub name: String,
}

/// The windows, the one used last at the end.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Windows(Vec<Win>);

/// A window's label, by its place: `main`, then `w2` to `w8`. By place and
/// not by organization, since a window can change organization and a label
/// cannot, and since a place is what its size and position are saved under.
fn label_at(n: usize) -> String {
    match n {
        0 => FIRST.to_string(),
        n => format!("w{}", n + 1),
    }
}

impl Windows {
    /// The list as saved. A file that is broken, or was edited by hand into
    /// something it cannot be -- a label no window has, one twice, an
    /// organization in two windows -- gives what is left of it, and nothing
    /// at all is one window, as on a first run.
    pub fn read(bytes: &[u8]) -> Windows {
        let saved: Vec<serde_json::Value> = serde_json::from_slice(bytes).unwrap_or_default();
        let mut out = Windows::default();
        for v in saved {
            let Ok(w) = serde_json::from_value::<Win>(v) else {
                continue;
            };
            let known = (0..MOST).any(|n| label_at(n) == w.label);
            let twice = out
                .0
                .iter()
                .any(|x| x.label == w.label || (w.org.is_some() && x.org == w.org));
            if known && !twice {
                out.0.push(Win {
                    name: clean(&w.name),
                    ..w
                });
            }
        }
        out
    }

    pub fn json(&self) -> Vec<u8> {
        serde_json::to_vec_pretty(&self.0).unwrap_or_default()
    }

    pub fn all(&self) -> &[Win] {
        &self.0
    }

    /// The window that shows an organization.
    pub fn of(&self, org: i64) -> Option<&str> {
        self.0
            .iter()
            .find(|w| w.org == Some(org))
            .map(|w| w.label.as_str())
    }

    /// The one used last.
    pub fn last(&self) -> Option<&str> {
        self.0.last().map(|w| w.label.as_str())
    }

    /// Where a link goes: the window that shows its organization, else the
    /// one used last.
    pub fn for_link(&self, org: Option<i64>) -> Option<&str> {
        org.and_then(|o| self.of(o)).or_else(|| self.last())
    }

    /// The organizations the other windows show.
    pub fn others(&self, label: &str) -> Vec<i64> {
        self.0
            .iter()
            .filter(|w| w.label != label)
            .filter_map(|w| w.org)
            .collect()
    }

    /// A window came to the front. True when it was not the last used.
    pub fn used(&mut self, label: &str) -> bool {
        let Some(i) = self.0.iter().position(|w| w.label == label) else {
            return false;
        };
        if i + 1 == self.0.len() {
            return false;
        }
        let w = self.0.remove(i);
        self.0.push(w);
        true
    }

    /// Room for one more, on an organization: its label, the first place free.
    /// None when the organization has a window, or there are `MOST`.
    pub fn add(&mut self, org: Option<i64>, name: &str) -> Option<String> {
        if org.is_some_and(|o| self.of(o).is_some()) {
            return None;
        }
        let label = (0..MOST)
            .map(label_at)
            .find(|l| self.0.iter().all(|w| &w.label != l))?;
        self.0.push(Win {
            label: label.clone(),
            org,
            name: clean(name),
        });
        Some(label)
    }

    pub fn remove(&mut self, label: &str) {
        self.0.retain(|w| w.label != label);
    }

    /// A window's page says which organization it shows. False when another
    /// window shows that one: it keeps it, and this window is as it was.
    pub fn show(&mut self, label: &str, org: i64, name: &str) -> bool {
        if self.of(org).is_some_and(|l| l != label) {
            return false;
        }
        if let Some(w) = self.0.iter_mut().find(|w| w.label == label) {
            w.org = Some(org);
            w.name = clean(name);
        }
        true
    }
}

/// A name for a title bar: one line, and not a long one.
fn clean(name: &str) -> String {
    let one = name.split_whitespace().collect::<Vec<_>>().join(" ");
    one.chars().filter(|c| !c.is_control()).take(80).collect()
}

/// A window's title: whose it is, then what. With no name -- there is one
/// organization, and nothing to tell apart -- it is snyvi, as it was.
pub fn title(name: &str) -> String {
    match clean(name).as_str() {
        "" => "snyvi".into(),
        n => format!("{n} · snyvi"),
    }
}

/// A link without its `to`, and the organization it named.
pub fn heading(mut url: tauri::Url) -> (tauri::Url, Option<i64>) {
    let pairs: Vec<(String, String)> = url
        .query_pairs()
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect();
    let Some(to) = pairs.iter().find(|(k, _)| k == TO_KEY) else {
        return (url, None);
    };
    let org = to.1.parse().ok();
    let rest: Vec<_> = pairs.iter().filter(|(k, _)| k != TO_KEY).collect();
    if rest.is_empty() {
        url.set_query(None);
    } else {
        url.query_pairs_mut().clear().extend_pairs(rest);
    }
    (url, org)
}

/// The capability on a first URL's fragment (`src/desktop.rs`), which every
/// window this program opens after it is given too: they are one program, on
/// one screen, of one reader.
pub fn capability(url: &tauri::Url) -> Option<String> {
    let cap = url.fragment()?.strip_prefix("cap=")?;
    let cap = cap.split('&').next().unwrap_or(cap);
    (cap.len() == 64 && cap.bytes().all(|b| b.is_ascii_hexdigit())).then(|| cap.to_string())
}

/// A URL that opens on an organization.
pub fn on_org(mut url: tauri::Url, org: Option<i64>) -> tauri::Url {
    if let Some(o) = org {
        url.query_pairs_mut().append_pair(ORG_KEY, &o.to_string());
    }
    url
}

/// A link for a window still on its way to `first`, the address it was made
/// on: with what that page had not read yet, its mark, its organization and
/// its capability. A page takes those off its address as it reads them, so a
/// window that has read them gets the link as it is. Without this, a link in
/// a window's first half second left it a page that may show no desk.
pub fn catching(mut url: tauri::Url, first: &tauri::Url) -> tauri::Url {
    let Some(cap) = capability(first) else {
        return url;
    };
    for (k, v) in first.query_pairs() {
        if ["window", ORG_KEY].contains(&&*k) && !url.query_pairs().any(|(has, _)| has == k) {
            url.query_pairs_mut().append_pair(&k, &v);
        }
    }
    if capability(&url).is_none() {
        let rest = url.fragment().filter(|f| !f.is_empty());
        let frag = rest.map_or(String::new(), |f| format!("&{f}"));
        url.set_fragment(Some(&format!("cap={cap}{frag}")));
    }
    url
}

#[cfg(test)]
mod tests {
    use super::*;

    fn two() -> Windows {
        let mut w = Windows::default();
        assert_eq!(w.add(Some(5), "mRova"), Some("main".into()));
        assert_eq!(w.add(Some(7), "OhMyDog"), Some("w2".into()));
        w
    }

    #[test]
    fn a_link_goes_to_its_organizations_window_or_the_one_used_last() {
        let mut w = two();
        assert_eq!(w.for_link(Some(5)), Some("main"));
        assert_eq!(w.for_link(Some(7)), Some("w2"));
        assert_eq!(w.for_link(Some(9)), Some("w2"), "open nowhere: used last");
        assert_eq!(w.for_link(None), Some("w2"));
        assert!(w.used("main"));
        assert!(!w.used("main"), "it already was");
        assert!(!w.used("w9"), "no such window");
        assert_eq!(w.for_link(None), Some("main"));
        assert_eq!(Windows::default().for_link(Some(5)), None);
    }

    #[test]
    fn an_organization_has_one_window() {
        let mut w = two();
        assert_eq!(w.add(Some(7), "again"), None);
        assert!(!w.show("main", 7, "OhMyDog"), "w2 has it");
        assert_eq!(w.of(5), Some("main"), "and main is as it was");
        assert!(w.show("main", 6, "Personal"));
        assert_eq!((w.of(5), w.of(6)), (None, Some("main")));
        assert!(w.show("main", 6, "Mine"), "its own, said again");
        assert_eq!(w.others("main"), [7]);
        assert_eq!(w.others("w2"), [6]);
    }

    #[test]
    fn a_closed_windows_place_is_the_next_ones() {
        let mut w = two();
        w.remove("main");
        assert_eq!(w.for_link(Some(5)), Some("w2"));
        assert_eq!(w.add(Some(8), ""), Some("main".into()));
        for n in 0..MOST - 2 {
            assert!(w.add(Some(100 + n as i64), "").is_some());
        }
        assert_eq!(w.add(Some(200), ""), None, "as many as there can be");
    }

    #[test]
    fn the_list_comes_back_as_it_was_and_a_damaged_one_does_no_harm() {
        let mut w = two();
        w.used("main");
        assert_eq!(Windows::read(&w.json()), w);
        for broken in ["", "{", "{}", "null", "[1, \"x\", {}]"] {
            assert_eq!(Windows::read(broken.as_bytes()), Windows::default());
        }
        let odd = r#"[{"label":"w3","org":1,"name":"A\nB"}, {"label":"w3","org":2},
            {"label":"w4","org":1}, {"label":"evil","org":3}, {"label":"w5"}, {"label":"w6","org":"x"}]"#;
        let w = Windows::read(odd.as_bytes());
        let kept: Vec<_> = w.all().iter().map(|w| (&w.label[..], w.org)).collect();
        assert_eq!(kept, [("w3", Some(1)), ("w5", None)]);
        assert_eq!(w.all()[0].name, "A B");
    }

    #[test]
    fn a_title_names_the_organization() {
        assert_eq!(title("mRova.Rocks"), "mRova.Rocks · snyvi");
        assert_eq!(title("  "), "snyvi");
        assert_eq!(title(&"x".repeat(500)).chars().count(), 80 + 8);
    }

    #[test]
    fn a_links_heading_comes_off_and_the_rest_stays() {
        let h = |u: &str| {
            let (url, org) = heading(u.parse().unwrap());
            (url.to_string(), org)
        };
        let base = "http://127.0.0.1:7777";
        assert_eq!(
            h(&format!("{base}/d/a?to=5#L4")),
            (format!("{base}/d/a#L4"), Some(5))
        );
        assert_eq!(
            h(&format!("{base}/d/a?v=2&to=5&window=1#cap=x")),
            (format!("{base}/d/a?v=2&window=1#cap=x"), Some(5))
        );
        assert_eq!(
            h(&format!("{base}/?to=x")),
            (format!("{base}/"), None),
            "not a number is no organization"
        );
        assert_eq!(
            h(&format!("{base}/?pair=a-b")),
            (format!("{base}/?pair=a-b"), None)
        );
    }

    #[test]
    fn a_window_opened_later_has_the_capability_and_its_organization() {
        let cap = "a1".repeat(32);
        let at = |f: &str| capability(&format!("http://h:1/?window=1{f}").parse().unwrap());
        assert_eq!(at(&format!("#cap={cap}")), Some(cap.clone()));
        assert_eq!(at(&format!("#cap={cap}&L4-L9")), Some(cap.clone()));
        assert_eq!(at(""), None);
        assert_eq!(at("#cap=short"), None);
        assert_eq!(at("#onyou"), None);
        let url = on_org(
            format!("http://h:1/?window=1#cap={cap}").parse().unwrap(),
            Some(5),
        );
        assert_eq!(
            url.to_string(),
            format!("http://h:1/?window=1&org=5#cap={cap}")
        );
    }

    #[test]
    fn a_link_in_a_windows_first_moment_keeps_what_its_page_had_not_read() {
        let cap = "a1".repeat(32);
        let u = |s: &str| s.parse::<tauri::Url>().unwrap();
        let first = u(&format!("http://h:1/?window=2.7.0&org=5#cap={cap}"));
        assert_eq!(
            catching(u("http://h:1/d/x#L4-L9"), &first).to_string(),
            format!("http://h:1/d/x?window=2.7.0&org=5#cap={cap}&L4-L9")
        );
        assert_eq!(
            catching(u("http://h:1/"), &first).to_string(),
            first.to_string()
        );
        // Read already: the link goes as it is.
        let read = u("http://h:1/desk/3");
        assert_eq!(
            catching(u("http://h:1/d/x#L4"), &read).to_string(),
            "http://h:1/d/x#L4"
        );
    }
}
