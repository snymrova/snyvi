//! 2.1: a panel's screen as plain lines, for its Peep (ui/peep.js). A part of
//! `pane`: it reads the pane's own screen, and is kept apart for its size.

use super::*;

/// The most lines a glance carries, counted from the screen's foot: what a
/// Peep shows of a panel is where its agent is now, not its history.
const GLANCE_LINES: usize = 60;

impl Panes {
    /// The screen of a pane this daemon has running, as text, its last
    /// `GLANCE_LINES` lines. `None` when it is not live: a closed pane, or
    /// one let go of while idle, is not woken to be looked at.
    pub fn glance(&self, id: &str) -> Option<Vec<String>> {
        let l = self.live.lock().unwrap().get(id).cloned()?;
        let i = l.inner.lock().unwrap();
        let mut lines = i.screen.screen_text();
        let cut = lines.len().saturating_sub(GLANCE_LINES);
        Some(lines.split_off(cut))
    }
}
