//! A line that comes back (1.50, routines): `newsroom · every day 07:30`.
//! The tail is read here, beside the dates it borrows its words from, and
//! only by the routines' own door (`crate::routine::from_line`): a note's
//! date never reads `every`, and a routine's hour is changed in its sheet,
//! never by the chip's menu.
//!
//! The forms, each with an hour or 09:00 without one: `every day`, `daily`,
//! `every weekday`, `weekdays`, `every mon`, `every 1st` (to the 28th, so
//! every month has one). `at` before the hour is allowed and dropped.
//!
//! 1.63: one line may name several hours, `every day 09:30 13:00 17:30`
//! (`Times`), up to `HOURS_MAX`; the sheet keeps each hour as a time of its
//! own (`crate::routine::times`), so each has its own next.
//!
//! 2.5 (plan 607bac8090, part 2): two more whens. `every hour 8-20` is each
//! whole hour of a window, kept as one time whose next is the next such
//! hour. And a when with no `every` is **once** (`once`): `today 19:00`,
//! `tomorrow 9`, `23 dec 9:00`, `fri 19:30`, read by the notes' own date
//! reader, kept as the moment it names. It rings one time and never again.

use super::{clock, weekday};
use time::{Date, OffsetDateTime, PrimitiveDateTime, Time, UtcOffset, Weekday};

/// Which days a routine runs on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cadence {
    Daily,
    Weekdays,
    Weekly(Weekday),
    /// The day of the month, 1 to 28.
    Monthly(u8),
    /// 2.5: each whole hour from the first to the last, both counted:
    /// `every hour 8-20` is thirteen runs a day, and one time.
    Hourly(u8, u8),
    /// 2.5: one moment, and never again.
    Once(i64),
}

impl Cadence {
    /// Whether neighbours with this cadence are one line of several hours
    /// (`every day 09:30 13:00`). A window of hours and a moment are each a
    /// line of their own.
    pub fn folds(&self) -> bool {
        !matches!(self, Cadence::Hourly(..) | Cadence::Once(_))
    }
}

/// The days and the hour.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Every {
    pub cadence: Cadence,
    pub at: (u8, u8),
}

/// The most words a tail is read over: `every day 09:30 13:00 17:30 19:00`.
const TAIL_MAX: usize = 8;
/// The most hours one line names.
pub const HOURS_MAX: usize = 6;

/// One cadence and its hours, in order: a line of the sheet's When.
#[derive(Clone, Debug, PartialEq)]
pub struct Times {
    pub cadence: Cadence,
    pub at: Vec<(u8, u8)>,
}

/// One hour alone, `every day 07:30`: what a time of a routine keeps.
pub fn every(words: &str) -> Option<Every> {
    let t = every_times(words)?;
    match t.at.as_slice() {
        [at] => Some(Every {
            cadence: t.cadence,
            at: *at,
        }),
        _ => None,
    }
}

/// A cadence and one or more hours: `every day 09:30 13:00`, `weekdays 9`,
/// `every mon at 7:30 pm`.
pub fn every_times(words: &str) -> Option<Times> {
    let t: Vec<String> = words
        .split_whitespace()
        .map(|w| w.to_lowercase().trim_end_matches(['.', '!']).to_string())
        .collect();
    let t: Vec<&str> = t.iter().map(String::as_str).collect();
    // 1.67: `every 6 hours`, before `every <day>` reads the number as one.
    if let ["every", n, "hours" | "hrs" | "h", rest @ ..] = t.as_slice() {
        return spaced(n, rest);
    }
    // 2.5: `every hour 8-20`, before `every <day>` reads `hour` as one.
    if let ["every", "hour", rest @ ..] | ["hourly", rest @ ..] = t.as_slice() {
        return hourly(rest);
    }
    let (cadence, rest) = match t.as_slice() {
        ["daily", rest @ ..] => (Cadence::Daily, rest),
        ["weekdays", rest @ ..] => (Cadence::Weekdays, rest),
        ["every", "day", rest @ ..] => (Cadence::Daily, rest),
        ["every", "weekday", rest @ ..] => (Cadence::Weekdays, rest),
        ["every", w, rest @ ..] => match weekday(w) {
            Some(wd) => (Cadence::Weekly(wd), rest),
            None => (Cadence::Monthly(ordinal(w)?), rest),
        },
        _ => return None,
    };
    let rest = match rest {
        ["at", rest @ ..] => rest,
        rest => rest,
    };
    let at = if rest.is_empty() {
        vec![(9, 0)]
    } else if let Some(one) = clock(rest) {
        vec![one]
    } else {
        hours(rest)?
    };
    Some(Times { cadence, at })
}

/// `every 6 hours`, `every 8 hours from 7` (1.67): the hours of a day that
/// far apart, from midnight or the hour named, as one daily line, so each
/// is a time of its own like any other. Only a spacing that divides the day
/// and fits `HOURS_MAX`: 4, 6, 8 or 12.
fn spaced(n: &str, rest: &[&str]) -> Option<Times> {
    let n: u8 = n.parse().ok()?;
    if ![4, 6, 8, 12].contains(&n) {
        return None;
    }
    let (h0, m) = match rest {
        [] => (0, 0),
        ["from", at @ ..] | ["at", at @ ..] if !at.is_empty() => clock(at)?,
        _ => return None,
    };
    let mut at: Vec<(u8, u8)> = (0..24 / n).map(|i| ((h0 + i * n) % 24, m)).collect();
    at.sort_unstable();
    Some(Times {
        cadence: Cadence::Daily,
        at,
    })
}

/// `every hour 8-20`, `every hour from 8 to 20`, `every hour` (2.5): the
/// whole hours of a window, the last one counted. Whole hours only: a
/// session every few minutes is never what a routine is. The window is
/// within one day, and more than one hour of it.
fn hourly(rest: &[&str]) -> Option<Times> {
    let hour = |w: &str| -> Option<u8> {
        let (h, m) = clock(&[w])?;
        (m == 0).then_some(h)
    };
    let (a, b) = match rest {
        [] => (0, 23),
        ["from", a, "to", b] | [a, "to", b] | [a, "-", b] => (hour(a)?, hour(b)?),
        [one] => {
            let (a, b) = one.split_once(['-', '–'])?;
            (hour(a)?, hour(b)?)
        }
        _ => return None,
    };
    (a < b).then(|| Times {
        cadence: Cadence::Hourly(a, b),
        at: vec![(a, 0)],
    })
}

/// A when with no `every` (2.5): one moment, read by the notes' date reader
/// (`today 19:00`, `tomorrow 9`, `23 dec 9:00`, `fri 19:30`, `in 2 h`).
/// `None` when it is not a date or has passed.
pub fn once(words: &str, now: i64, off: UtcOffset) -> Option<Times> {
    let at = super::parse_at(words, now, off)?;
    Some(once_at(at, off))
}

/// The moment `at` as a line of one time.
pub fn once_at(at: i64, off: UtcOffset) -> Times {
    Times {
        cadence: Cadence::Once(at),
        at: vec![hm_of(at, off)],
    }
}

/// The hour and minute a moment is at, where the reader is.
pub fn hm_of(at: i64, off: UtcOffset) -> (u8, u8) {
    OffsetDateTime::from_unix_timestamp(at)
        .map(|d| {
            let d = d.to_offset(off);
            (d.hour(), d.minute())
        })
        .unwrap_or((0, 0))
}

/// Several hours, `09:30 13:00`, `9 1 pm`, `9:30, 13:00 and 17:30`: each one
/// a clock, sorted, each once.
fn hours(rest: &[&str]) -> Option<Vec<(u8, u8)>> {
    let w: Vec<&str> = rest
        .iter()
        .map(|w| w.trim_end_matches(','))
        .filter(|w| !w.is_empty() && *w != "and")
        .collect();
    let mut v = Vec::new();
    let mut i = 0;
    while i < w.len() {
        let half = w
            .get(i + 1)
            .filter(|h| matches!(**h, "am" | "pm" | "a" | "p"));
        match half {
            Some(h) => {
                v.push(clock(&[w[i], h])?);
                i += 2;
            }
            None => {
                v.push(clock(&[w[i]])?);
                i += 1;
            }
        }
    }
    v.sort_unstable();
    v.dedup();
    (!v.is_empty() && v.len() <= HOURS_MAX).then_some(v)
}

/// `1st`, `2nd`, `3rd`, `4th` … `28th`.
fn ordinal(w: &str) -> Option<u8> {
    let cut = w.find(|c: char| !c.is_ascii_digit())?;
    let (n, suffix) = w.split_at(cut);
    let d: u8 = n.parse().ok()?;
    ((1..=28).contains(&d) && suffix == suffix_of(d)).then_some(d)
}

fn suffix_of(d: u8) -> &'static str {
    match d {
        1 | 21 => "st",
        2 | 22 => "nd",
        3 | 23 => "rd",
        _ => "th",
    }
}

/// A line with a cadence at its end: the words before it, and the cadence.
/// `None` when the tail is not one or is all there is. The tail starts at
/// the *last* `every` in reach, so a head that ends in an hour of its own
/// (`post at 9 · every day 10`) keeps it.
pub fn every_tail(text: &str) -> Option<(String, Times)> {
    let words: Vec<&str> = text.split_whitespace().collect();
    let n = words.len();
    let first = n.saturating_sub(TAIL_MAX);
    let start = (first..n).rfind(|&i| {
        matches!(
            words[i].to_lowercase().as_str(),
            "every" | "daily" | "weekdays" | "hourly"
        )
    })?;
    let e = every_times(&words[start..].join(" "))?;
    let mut head = &words[..start];
    if head
        .last()
        .is_some_and(|w| matches!(*w, "·" | "," | "-" | "—" | "|"))
    {
        head = &head[..head.len() - 1];
    }
    let rest = head
        .join(" ")
        .trim_end_matches([',', '·', ';', '-', '—', '|', ' '])
        .to_string();
    (!rest.is_empty()).then_some((rest, e))
}

impl Times {
    /// Each hour as one `Every`.
    pub fn each(&self) -> Vec<Every> {
        self.at
            .iter()
            .map(|at| Every {
                cadence: self.cadence,
                at: *at,
            })
            .collect()
    }

    /// Said back the one way: `every day 09:30 13:00`.
    pub fn words(&self) -> String {
        let mut each = self.each().into_iter();
        let Some(first) = each.next() else {
            return String::new();
        };
        let mut s = first.words();
        for e in each {
            s.push_str(&format!(" {:02}:{:02}", e.at.0, e.at.1));
        }
        s
    }

    /// The soonest next hour of all of them; 0 for a moment that has passed.
    pub fn next_after(&self, now: i64, off: UtcOffset) -> i64 {
        self.each()
            .iter()
            .map(|e| e.next_after(now, off))
            .filter(|&t| t > 0)
            .min()
            .unwrap_or(0)
    }
}

impl Every {
    /// The next hour after `now` on one of its days. A moment (2.5) is
    /// itself while it is ahead, and 0 once it has passed: never again.
    pub fn next_after(&self, now: i64, off: UtcOffset) -> i64 {
        if let Cadence::Once(at) = self.cadence {
            return if at > now { at } else { 0 };
        }
        let Ok(local) = OffsetDateTime::from_unix_timestamp(now) else {
            return now + 86_400;
        };
        let today = local.to_offset(off).date();
        let hours: Vec<u8> = match self.cadence {
            Cadence::Hourly(a, b) => (a..=b).collect(),
            _ => vec![self.at.0],
        };
        let minute = match self.cadence {
            Cadence::Hourly(..) => 0,
            _ => self.at.1,
        };
        let mut d: Date = today;
        for _ in 0..62 {
            if self.on(d) {
                for h in &hours {
                    let Ok(hm) = Time::from_hms(*h, minute, 0) else {
                        return now + 86_400;
                    };
                    let t = PrimitiveDateTime::new(d, hm)
                        .assume_offset(off)
                        .unix_timestamp();
                    if t > now {
                        return t;
                    }
                }
            }
            match d.next_day() {
                Some(n) => d = n,
                None => break,
            }
        }
        now + 86_400
    }

    fn on(&self, d: Date) -> bool {
        match self.cadence {
            Cadence::Daily | Cadence::Hourly(..) | Cadence::Once(_) => true,
            Cadence::Weekdays => !matches!(d.weekday(), Weekday::Saturday | Weekday::Sunday),
            Cadence::Weekly(wd) => d.weekday() == wd,
            Cadence::Monthly(n) => d.day() == n,
        }
    }

    /// Said back the one way, whatever was typed: `every day 07:30`.
    pub fn words(&self) -> String {
        let hm = format!("{:02}:{:02}", self.at.0, self.at.1);
        match self.cadence {
            Cadence::Daily => format!("every day {hm}"),
            Cadence::Weekdays => format!("every weekday {hm}"),
            Cadence::Weekly(wd) => {
                format!("every {} {hm}", format!("{wd:?}")[..3].to_lowercase())
            }
            Cadence::Monthly(n) => format!("every {n}{} {hm}", suffix_of(n)),
            Cadence::Hourly(a, b) => format!("every hour {a:02}-{b:02}"),
            Cadence::Once(at) => once_words(at, super::offset()),
        }
    }
}

/// A moment said back the one way, whatever was typed: `23 dec 2026 19:00`.
/// Its year is said so the words read back as the same moment, and as none
/// once it has passed: a moment never comes round again next year.
pub fn once_words(at: i64, off: UtcOffset) -> String {
    let Ok(d) = OffsetDateTime::from_unix_timestamp(at) else {
        return String::new();
    };
    let d = d.to_offset(off);
    format!(
        "{} {} {} {:02}:{:02}",
        d.day(),
        format!("{:?}", d.month())[..3].to_lowercase(),
        d.year(),
        d.hour(),
        d.minute()
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::Month;

    fn ist() -> UtcOffset {
        UtcOffset::from_hms(5, 30, 0).unwrap()
    }

    fn at(y: i32, m: u8, d: u8, h: u8, min: u8) -> i64 {
        PrimitiveDateTime::new(
            Date::from_calendar_date(y, Month::try_from(m).unwrap(), d).unwrap(),
            Time::from_hms(h, min, 0).unwrap(),
        )
        .assume_offset(ist())
        .unix_timestamp()
    }

    #[test]
    fn the_forms_read_and_say_themselves_back_one_way() {
        let cases = [
            ("every day 07:30", "every day 07:30"),
            ("daily 7:30", "every day 07:30"),
            ("every day at 7pm", "every day 19:00"),
            ("every weekday 9", "every weekday 09:00"),
            ("weekdays", "every weekday 09:00"),
            ("every mon 09:00", "every mon 09:00"),
            ("every Friday 18:30", "every fri 18:30"),
            ("every 1st", "every 1st 09:00"),
            ("every 22nd 10", "every 22nd 10:00"),
            ("every 3rd at 8:15 am", "every 3rd 08:15"),
        ];
        for (typed, said) in cases {
            let e = every(typed).unwrap_or_else(|| panic!("{typed}"));
            assert_eq!(e.words(), said, "{typed}");
        }
        for not in [
            "every",
            "every time the build fails",
            "every 31st",
            "every 2st",
            "every day 25:00",
            "each day",
            "every other mon",
        ] {
            assert_eq!(every(not), None, "{not}");
        }
    }

    #[test]
    fn the_tail_comes_off_a_line_and_the_rest_is_its_name() {
        let (name, e) = every_tail("newsroom · every day 07:30").unwrap();
        assert_eq!(e.at.len(), 1);
        assert_eq!(
            (name.as_str(), e.words().as_str()),
            ("newsroom", "every day 07:30")
        );
        let (name, e) = every_tail("/bench main, every weekday at 9").unwrap();
        assert_eq!(
            (name.as_str(), e.words().as_str()),
            ("/bench main", "every weekday 09:00")
        );
        assert_eq!(
            every_tail("every day 07:30"),
            None,
            "a tail and nothing else"
        );
        assert_eq!(every_tail("rerun every time the build fails"), None);
        assert_eq!(every_tail("post the note by fri 10"), None);
        // A head that ends in an hour of its own keeps it: the tail is the
        // last `every` in reach.
        let (name, e) = every_tail("post at 9 · every day 10").unwrap();
        assert_eq!(
            (name.as_str(), e.words().as_str()),
            ("post at 9", "every day 10:00")
        );
        let (name, e) = every_tail("standup, every day notes · every day 09:30").unwrap();
        assert_eq!(
            (name.as_str(), e.words().as_str()),
            ("standup, every day notes", "every day 09:30")
        );
        let (name, e) = every_tail("pro-forum · every day 09:30 13:00 17:30 21:00").unwrap();
        assert_eq!(name, "pro-forum");
        assert_eq!(e.words(), "every day 09:30 13:00 17:30 21:00");
    }

    #[test]
    fn every_n_hours_is_the_days_hours_that_far_apart() {
        assert_eq!(
            every_times("every 6 hours").unwrap().at,
            vec![(0, 0), (6, 0), (12, 0), (18, 0)]
        );
        assert_eq!(
            every_times("every 8 hours from 7").unwrap().words(),
            "every day 07:00 15:00 23:00"
        );
        assert_eq!(
            every_times("every 12 hours from 9:30 pm").unwrap().at,
            vec![(9, 30), (21, 30)]
        );
        assert!(every_times("every 5 hours").is_none());
        assert!(
            every_times("every 2 hours").is_none(),
            "more than a line holds"
        );
    }

    #[test]
    fn a_line_may_name_several_hours_and_each_is_its_own() {
        let t = every_times("every day 13:00 09:30").unwrap();
        assert_eq!(t.at, vec![(9, 30), (13, 0)], "sorted");
        assert_eq!(t.words(), "every day 09:30 13:00");
        assert_eq!(
            every_times("weekdays 9 1 pm").unwrap().at,
            vec![(9, 0), (13, 0)]
        );
        assert_eq!(
            every_times("every mon 9:30, 13:00 and 17:30")
                .unwrap()
                .words(),
            "every mon 09:30 13:00 17:30"
        );
        // Still one hour where one was meant.
        assert_eq!(
            every_times("every day at 7:30 pm").unwrap().at,
            vec![(19, 30)]
        );
        assert_eq!(
            every_times("every day 9 9").unwrap().at,
            vec![(9, 0)],
            "once"
        );
        assert_eq!(every_times("every day 1 2 3 4 5 6 7"), None, "six at most");
        assert_eq!(every_times("every day 09:30 lunch"), None);
        // `every` alone is one hour, as a time keeps it.
        assert_eq!(every("every day 09:30 13:00"), None);
        assert!(every("every day 09:30").is_some());
        let off = ist();
        assert_eq!(
            t.next_after(at(2026, 10, 24, 10, 0), off),
            at(2026, 10, 24, 13, 0)
        );
    }

    #[test]
    fn every_hour_is_each_whole_hour_of_its_window() {
        let t = every_times("every hour 8-20").unwrap();
        assert_eq!(t.cadence, Cadence::Hourly(8, 20));
        assert_eq!(t.at.len(), 1, "one time, however many hours");
        assert_eq!(t.words(), "every hour 08-20");
        for said in [
            "every hour from 8 to 20",
            "hourly 8 to 20",
            "every hour 8 - 20",
        ] {
            assert_eq!(
                every_times(said).unwrap().cadence,
                Cadence::Hourly(8, 20),
                "{said}"
            );
        }
        assert_eq!(
            every_times("every hour").unwrap().cadence,
            Cadence::Hourly(0, 23)
        );
        // Said back, it reads as itself.
        assert_eq!(
            every("every hour 08-20").unwrap().words(),
            "every hour 08-20"
        );
        for not in [
            "every hour 20-8",
            "every hour 9-9",
            "every hour 8:30-20",
            "every hour 8",
        ] {
            assert_eq!(every_times(not), None, "{not}");
        }
        let e = every("every hour 8-20").unwrap();
        let off = ist();
        // Before the window, inside it, on its last hour, and after.
        assert_eq!(
            e.next_after(at(2026, 10, 24, 6, 0), off),
            at(2026, 10, 24, 8, 0)
        );
        assert_eq!(
            e.next_after(at(2026, 10, 24, 8, 0), off),
            at(2026, 10, 24, 9, 0)
        );
        assert_eq!(
            e.next_after(at(2026, 10, 24, 19, 59), off),
            at(2026, 10, 24, 20, 0)
        );
        assert_eq!(
            e.next_after(at(2026, 10, 24, 20, 0), off),
            at(2026, 10, 25, 8, 0)
        );
    }

    #[test]
    fn a_when_with_no_every_is_once() {
        let off = ist();
        let now = at(2026, 12, 22, 10, 0);
        let cases = [
            ("today 19:00", at(2026, 12, 22, 19, 0)),
            ("tomorrow 9", at(2026, 12, 23, 9, 0)),
            ("23 dec 9:00", at(2026, 12, 23, 9, 0)),
            ("fri 19:30", at(2026, 12, 25, 19, 30)),
            ("3 jan 8", at(2027, 1, 3, 8, 0)),
        ];
        for (typed, when) in cases {
            let t = once(typed, now, off).unwrap_or_else(|| panic!("{typed}"));
            assert_eq!(t.cadence, Cadence::Once(when), "{typed}");
            let e = t.each()[0];
            assert_eq!(e.next_after(now, off), when, "{typed}");
            assert_eq!(e.next_after(when, off), 0, "never again");
        }
        assert_eq!(once("today 9:00", now, off), None, "it has passed");
        assert_eq!(once("whenever", now, off), None);
        // Said back with its year, it reads as the same moment.
        let said = once_words(at(2026, 12, 23, 9, 0), off);
        assert_eq!(said, "23 dec 2026 09:00");
        assert_eq!(
            once(&said, now, off).unwrap().cadence,
            Cadence::Once(at(2026, 12, 23, 9, 0))
        );
        assert_eq!(once(&said, at(2026, 12, 24, 0, 0), off), None);
    }

    #[test]
    fn the_next_hour_is_before_at_or_after_todays() {
        // Saturday 24 October 2026.
        let e = every("every day 07:30").unwrap();
        assert_eq!(
            e.next_after(at(2026, 10, 24, 6, 0), ist()),
            at(2026, 10, 24, 7, 30)
        );
        assert_eq!(
            e.next_after(at(2026, 10, 24, 7, 30), ist()),
            at(2026, 10, 25, 7, 30)
        );
        assert_eq!(
            e.next_after(at(2026, 10, 24, 21, 0), ist()),
            at(2026, 10, 25, 7, 30)
        );
        // A weekend is stepped over.
        let w = every("every weekday 9").unwrap();
        assert_eq!(
            w.next_after(at(2026, 10, 24, 6, 0), ist()),
            at(2026, 10, 26, 9, 0)
        );
        assert_eq!(
            w.next_after(at(2026, 10, 26, 8, 0), ist()),
            at(2026, 10, 26, 9, 0)
        );
        let m = every("every mon 09:00").unwrap();
        assert_eq!(
            m.next_after(at(2026, 10, 26, 9, 0), ist()),
            at(2026, 11, 2, 9, 0)
        );
        // The month's end, and the year's.
        let f = every("every 1st").unwrap();
        assert_eq!(
            f.next_after(at(2026, 10, 24, 6, 0), ist()),
            at(2026, 11, 1, 9, 0)
        );
        assert_eq!(
            f.next_after(at(2026, 12, 1, 9, 0), ist()),
            at(2027, 1, 1, 9, 0)
        );
        let late = every("every 28th 23:59").unwrap();
        assert_eq!(
            late.next_after(at(2027, 2, 28, 23, 59), ist()),
            at(2027, 3, 28, 23, 59)
        );
    }
}
