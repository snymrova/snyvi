//! What came of a run, in four words (2.5, plan 607bac8090, part 3): it
//! **did** something, there was **nothing** to do, it **needs you**, or it
//! **failed**. Until 2.5 a run's state was free text, fourteen different
//! ones in two months, and the rail could not say which of them meant the
//! work was done.
//!
//! The run says it itself, in the last line it writes, with no tool and no
//! argument to learn:
//!
//! - `nothing: no new posts since 09:00` — it looked and there was nothing.
//! - `finished: all 41 questions are posted` — its job is over. The routine
//!   **ends**: it leaves the rail for History, where the reader can start it
//!   again. This is how a job with an end is a routine and not a daily line
//!   that keeps firing (`post-r1105-poop` ran 43 times).
//! - any other last line — it did something, and the line says what.
//!
//! What is not the run's to say is read from how it ended: a question still
//! open is `needs you`, and an error, a stop or a limit is `failed`, with
//! the old state kept beside it as the reason.
//!
//! A script's last printed line is read the same way.

/// The four outcomes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Did,
    Nothing,
    NeedsYou,
    Failed,
}

impl Outcome {
    /// As stored and as said: `did`, `nothing`, `needs you`, `failed`.
    pub fn word(self) -> &'static str {
        match self {
            Outcome::Did => "did",
            Outcome::Nothing => "nothing",
            Outcome::NeedsYou => "needs you",
            Outcome::Failed => "failed",
        }
    }

    /// What a run's state alone says, with no last line to read: `done` did
    /// something, `quiet` (its check said no) is nothing, any other is why
    /// it failed. Migration 53 backfills old runs the same way.
    pub fn of_state(state: &str) -> Outcome {
        match state {
            "done" => Outcome::Did,
            "quiet" => Outcome::Nothing,
            _ => Outcome::Failed,
        }
    }
}

/// A run's end, read.
#[derive(Clone, Debug, PartialEq)]
pub struct Read {
    pub outcome: Outcome,
    /// Its last line began `finished:`: the routine's job is over.
    pub finished: bool,
    /// The line History keeps, without the word it began with.
    pub line: String,
}

/// The words a last line may begin with, lower case, each with its colon.
const NOTHING: &str = "nothing:";
const FINISHED: &str = "finished:";

/// The last line that says something, with what Markdown puts before a
/// word taken off: `**finished:** all posted` reads as `finished: all posted`.
fn last_line(said: &str) -> String {
    said.lines()
        .rev()
        .map(|l| {
            l.trim()
                .trim_start_matches(['*', '_', '`', '>', '#', '-', ' '])
                .replace("**", "")
        })
        .find(|l| !l.is_empty())
        .unwrap_or_default()
}

/// `line` after `word`, when it begins with it in any case; Markdown's
/// closing marks after the colon go too.
fn after<'a>(line: &'a str, word: &str) -> Option<&'a str> {
    let head = line.get(..word.len())?;
    head.eq_ignore_ascii_case(word)
        .then(|| line[word.len()..].trim_start_matches(['*', '_', '`', ' ']))
}

/// Read a run's end: its `state` as the runner says it (`done`, or why it
/// stopped), what it said last (`said`, a message or a script's output),
/// and whether a question of its own is still open (`asked`).
///
/// A run that did not end `done` failed, whatever it wrote. `finished:`
/// wins over an open question: the job is over, and the question is still
/// on the reader's list.
pub fn read(state: &str, said: &str, asked: bool) -> Read {
    let line = last_line(said);
    if state != "done" {
        return Read {
            outcome: Outcome::Failed,
            finished: false,
            line,
        };
    }
    if let Some(rest) = after(&line, FINISHED) {
        return Read {
            outcome: Outcome::Did,
            finished: true,
            line: rest.to_string(),
        };
    }
    if asked {
        return Read {
            outcome: Outcome::NeedsYou,
            finished: false,
            line,
        };
    }
    match after(&line, NOTHING) {
        Some(rest) => Read {
            outcome: Outcome::Nothing,
            finished: false,
            line: rest.to_string(),
        },
        None => Read {
            outcome: Outcome::Did,
            finished: false,
            line,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_line_says_what_came_of_it() {
        let r = read(
            "done",
            "Checked the forum.\n\nnothing: no new posts since 09:00\n",
            false,
        );
        assert_eq!(r.outcome, Outcome::Nothing);
        assert_eq!(r.line, "no new posts since 09:00");
        assert!(!r.finished);

        let r = read(
            "done",
            "Posted question 41.\n**Finished:** all 41 are posted",
            false,
        );
        assert_eq!(r.outcome, Outcome::Did);
        assert!(r.finished);
        assert_eq!(r.line, "all 41 are posted");

        let r = read("done", "Posted two replies and queued a third.", false);
        assert_eq!(r.outcome, Outcome::Did);
        assert_eq!(r.line, "Posted two replies and queued a third.");

        // Only the last line counts: a `nothing:` above it is prose.
        let r = read(
            "done",
            "nothing: so far\nThen found one and posted it.",
            false,
        );
        assert_eq!(r.outcome, Outcome::Did);
        // A word that only starts the same is not the word.
        assert_eq!(read("done", "nothing much", false).outcome, Outcome::Did);
        assert_eq!(read("done", "", false).outcome, Outcome::Did);
    }

    #[test]
    fn how_it_ended_outranks_what_it_wrote() {
        let r = read("stopped at 25 min", "nothing: all quiet", false);
        assert_eq!(r.outcome, Outcome::Failed);
        assert!(!r.finished);
        assert!(!read("ended: rate_limit", "finished: done", false).finished);

        // A question still open is the reader's, unless the job is over.
        assert_eq!(
            read("done", "nothing: waiting", true).outcome,
            Outcome::NeedsYou
        );
        let r = read("done", "finished: posted the last one", true);
        assert!(r.finished);
        assert_eq!(r.outcome, Outcome::Did);
    }

    #[test]
    fn a_state_alone_reads_as_the_backfill_does() {
        assert_eq!(Outcome::of_state("done"), Outcome::Did);
        assert_eq!(Outcome::of_state("quiet"), Outcome::Nothing);
        for s in [
            "skipped: desk parked",
            "stopped by you",
            "ended",
            "gate failed: 2",
        ] {
            assert_eq!(Outcome::of_state(s), Outcome::Failed, "{s}");
        }
        assert_eq!(Outcome::NeedsYou.word(), "needs you");
    }
}
