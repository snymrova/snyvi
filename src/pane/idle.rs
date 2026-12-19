//! Panes let go of when idle (memory audit 2026-12-13). A part of `pane`:
//! it reads the pane's own state, and is kept apart for its size.

use super::*;

/// A pane with no process, nobody watching and nothing unsaved is let go of
/// after this long quiet (memory audit 2026-12-13): each one held its grid,
/// the alternate screen, the copy last shown, up to 2 MB of old text and
/// 2 MB of scrollback, for every pane looked at since the daemon started.
/// `get` reads it back from disk, as after a restart.
pub(super) const LET_GO_AFTER: Duration = Duration::from_secs(600);

impl Panes {
    /// Let go of every pane that is idle by `idle`: it is on disk and nothing
    /// in memory is its own. The frames task holds the pane at most 30 s past
    /// this, waiting on a wake that never comes.
    pub(super) fn let_go_idle(&self) {
        let _w = self.writing.lock().unwrap();
        let gone: Vec<String> = {
            let mut live = self.live.lock().unwrap();
            let ids: Vec<String> = live
                .iter()
                .filter(|(_, l)| idle(&l.inner.lock().unwrap(), l.tx.receiver_count()))
                .map(|(id, _)| id.clone())
                .collect();
            for id in &ids {
                live.remove(id);
            }
            ids
        };
        let mut told = self.told.lock().unwrap();
        for id in gone {
            told.remove(&id);
        }
    }
}

/// A pane that can be let go of (`Panes::let_go_idle`): no process, no page
/// watching, nothing unsaved, nothing on it the reader has yet to see -- a
/// death in the back, an offer, a resume -- and quiet for `LET_GO_AFTER`.
pub(super) fn idle(i: &Inner, watchers: usize) -> bool {
    let s = &i.status;
    i.proc.is_none()
        && watchers == 0
        && !i.unsaved
        && !(s.running || s.blocked || s.offer || s.resume || s.crashed)
        && i.wrote.elapsed() >= LET_GO_AFTER
        && i.saved_at.elapsed() >= LET_GO_AFTER
}
