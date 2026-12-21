//! A board over HTTP (`crate::board`, docs/BOARD.md), and the reader's focus
//! (`crate::focus`).
//!
//! The agent's routes are on the token, through `agent_pane`, and reach only
//! the pane's own desk's folder: `board_read`, `frame_write` (and its hide),
//! `board_arrange`, `frame_look`, `board_export`, `read_focus`, and
//! `open_view`, which opens a view on the reader's screen. The page's
//! are on the capability, through `refuse_desk`: the same read, and setting
//! the focus. A token still mints no capability and starts no command.
//!
//! A frame's HTML is never served from here. A frame is a document, and the
//! page loads it from the document's own route (`/api/docs/{id}/blob`) with
//! that route's CSP, as an HTML document is shown -- an iframe could not
//! carry the capability anyway. So the read names each frame's document,
//! and puts a frame file no version names yet (one written by hand, or with
//! Claude's Write tool) through `receive` first.

use super::*;
use crate::board;

fn refused(e: anyhow::Error) -> Response {
    (
        StatusCode::BAD_REQUEST,
        Json(json!({ "error": format!("{e:#}") })),
    )
        .into_response()
}

fn no_board(name: &str) -> Response {
    (
        StatusCode::NOT_FOUND,
        Json(json!({ "error": format!("this desk has no board \"{name}\" yet; frame_write makes it") })),
    )
        .into_response()
}

/// A board's directory on a desk, or the answer to refuse with.
fn board_dir(root: &str, name: &str) -> Result<std::path::PathBuf, Box<Response>> {
    match board::dir(std::path::Path::new(root), name, false) {
        Ok(Some(d)) => Ok(d),
        Ok(None) => Err(Box::new(no_board(name))),
        Err(e) => Err(Box::new(refused(e))),
    }
}

#[derive(Deserialize, Default)]
pub(crate) struct BoardQ {
    /// The last read's hash: unchanged, and the read says only that.
    #[serde(default)]
    pub(crate) since: Option<String>,
}

/// A frame file's newest document and how many versions it has, by its
/// path, for as long as its hash is the one they were read under (`versions`).
/// A write to the frame forgets it (`unseen`): the same bytes written again
/// are still a version more.
type Seen = std::sync::Mutex<std::collections::HashMap<String, (String, String, usize)>>;
static SEEN: std::sync::OnceLock<Seen> = std::sync::OnceLock::new();
const SEEN_MAX: usize = 20_000;

fn seen() -> &'static Seen {
    SEEN.get_or_init(Default::default)
}

fn unseen(path: &std::path::Path) {
    seen().lock().unwrap().remove(&*path.to_string_lossy());
}

/// Each frame's newest version and how many it has, putting a frame file
/// that is ahead of its newest version into the store first, quietly.
/// Off the executor: these are store reads and, now and then, a render.
fn versions(
    app: &Arc<App>,
    desk: i64,
    root: &str,
    board_name: &str,
    dir: &std::path::Path,
    frames: &[board::FrameRead],
    pane: Option<&str>,
) -> Vec<(Option<String>, usize)> {
    let project = crate::receive::desk_project(root).0;
    let mut filed = false;
    let out = frames
        .iter()
        .map(|f| {
            let Some(path) = board::frame_file(dir, &f.frame.id) else {
                return (None, 0);
            };
            let sp = path.to_string_lossy().into_owned();
            // 2.3: a frame whose file has not changed since it was last
            // looked up is the same document at the same count. Two store
            // reads a frame, on every read of a board, were most of what a
            // read of 500 sections took.
            if !f.missing {
                if let Some((h, doc, n)) = seen().lock().unwrap().get(&sp) {
                    if *h == f.hash {
                        return (Some(doc.clone()), *n);
                    }
                }
            }
            let mut latest = app.store.latest_for_path(&project, &sp).ok().flatten();
            let behind = latest
                .as_ref()
                .is_none_or(|d| !d.content_hash.starts_with(&f.hash));
            if !f.missing && behind {
                let p = board::payload(std::path::Path::new(root), board_name, &path, pane);
                if let Ok(r) = crate::receive::receive(&app.store, &app.renderer, p) {
                    emit_doc(app, doc_event(app, &r));
                    latest = Some(r.doc);
                    filed = true;
                }
            }
            match latest {
                Some(d) => {
                    let n = app.store.history(d.project_id, &sp).map_or(1, |h| h.len());
                    if !f.missing && d.content_hash.starts_with(&f.hash) {
                        let mut m = seen().lock().unwrap();
                        if m.len() >= SEEN_MAX {
                            m.clear();
                        }
                        m.insert(sp, (f.hash.clone(), d.id.clone(), n));
                    }
                    (Some(d.id), n)
                }
                None => (None, 0),
            }
        })
        .collect();
    if filed {
        board_moved(app, desk, board_name);
    }
    out
}

/// A live frame's numbers (1.61, C7): read here, from what snyvi already
/// holds, for the window to post into the frame and for the agent's
/// board_read. Only `threads` today (`told::SOURCES`).
fn live_of(
    app: &Arc<App>,
    desk: i64,
    frames: &[board::FrameRead],
) -> serde_json::Map<String, serde_json::Value> {
    if !frames.iter().any(|f| f.frame.source == "threads") {
        return serde_json::Map::new();
    }
    let health = app
        .store
        .clocked(|c, _| crate::told::health(c, desk))
        .map(|h| json!(h))
        .unwrap_or(serde_json::Value::Null);
    frames
        .iter()
        .filter(|f| f.frame.source == "threads" && !health.is_null())
        .map(|f| (f.frame.id.clone(), health.clone()))
        .collect()
}

/// What a board's pictures are drawn from besides each frame (2.3,
/// `board_pic`): its shared CSS, the tokens and the live numbers.
struct Drawn {
    css: String,
    css_net: bool,
    vars: Vec<(String, String)>,
    live: serde_json::Map<String, serde_json::Value>,
}

impl Drawn {
    fn of(
        app: &Arc<App>,
        root: &str,
        desk: i64,
        dir: &std::path::Path,
        frames: &[board::FrameRead],
    ) -> Drawn {
        let css = board::shared_css(dir);
        Drawn {
            css_net: board::loads_net(&css),
            css,
            vars: board::tokens(std::path::Path::new(root)).vars,
            live: live_of(app, desk, frames),
        }
    }

    /// The key of `f`'s picture; None for a frame a window can make no
    /// picture of: one with a script, one that loads from the network (or
    /// whose board's CSS does), one whose file is gone.
    fn key(&self, f: &board::FrameRead) -> Option<String> {
        if f.island || f.net || f.missing || self.css_net {
            return None;
        }
        let live = self
            .live
            .get(&f.frame.id)
            .map(|v| v.to_string())
            .unwrap_or_default();
        Some(crate::board_pic::key(
            &f.hash, &self.css, &self.vars, f.frame.w, f.frame.h, &live,
        ))
    }
}

fn pics_dir(app: &App) -> std::path::PathBuf {
    app.paths.data_dir.join(crate::board_pic::DIR)
}

/// The board as both sides read it: its frames with their place, size,
/// hash, newest version and count, the tokens and DESIGN.md's first
/// paragraph, and the reader's focus. `since` the last read's hash, and the
/// answer is only `unchanged`.
async fn board_read(
    app: &Arc<App>,
    root: String,
    desk: i64,
    name: String,
    since: Option<String>,
    pane: Option<String>,
) -> Response {
    let dir = match board_dir(&root, &name) {
        Ok(d) => d,
        Err(no) => return *no,
    };
    let held = app.clone();
    let read = tokio::task::spawn_blocking(move || {
        let (b, frames, files) = board::frames(&dir);
        let vs = versions(&held, desk, &root, &name, &dir, &frames, pane.as_deref());
        let drawn = Drawn::of(&held, &root, desk, &dir, &frames);
        let live = drawn.live.clone();
        let pics = pics_dir(&held);
        // The read's hash is the folder's, the versions' and the live
        // numbers': a frame put into the store just now changes it, though no
        // file did, and so does a thread told.
        let mut h = blake3::Hasher::new();
        h.update(files.as_bytes());
        for (doc, n) in &vs {
            h.update(format!("{}:{n};", doc.as_deref().unwrap_or("")).as_bytes());
        }
        if !live.is_empty() {
            h.update(
                serde_json::Value::Object(live.clone())
                    .to_string()
                    .as_bytes(),
            );
        }
        let hash = h.finalize().to_hex()[..16].to_string();
        if since.as_deref() == Some(hash.as_str()) {
            return json!({ "unchanged": true, "hash": hash });
        }
        let frames: Vec<serde_json::Value> = frames
            .iter()
            .zip(vs)
            .map(|(f, (doc, n))| {
                let mut v = json!(f);
                v["doc"] = json!(doc);
                v["versions"] = json!(n);
                // 2.3: the section's picture, and its height as the window
                // that took it measured it, so a section that is not drawn
                // live is still the right size.
                if let Some(k) = drawn.key(f) {
                    if let Some(h) = crate::board_pic::height(&pics, &k) {
                        v["pic_h"] = json!(h);
                    }
                    v["pic"] = json!(k);
                }
                v
            })
            .collect();
        json!({
            "id": name,
            "name": if b.name.is_empty() { name.clone() } else { b.name.clone() },
            "path": format!("{}/{name}", board::DIR),
            "hash": hash,
            "frames": frames,
            "tokens": board::tokens(std::path::Path::new(&root)),
            "css": drawn.css,
            "focus": held.focus.get(desk),
            "live": live,
        })
    })
    .await;
    match read {
        Ok(v) => Json(v).into_response(),
        Err(e) => err(anyhow::anyhow!("reading the board: {e}")),
    }
}

/// `board_read`: the board on this pane's desk.
pub(crate) async fn pane_board(
    State(app): S,
    headers: HeaderMap,
    Path((id, name)): Path<(String, String)>,
    Query(q): Query<BoardQ>,
) -> Response {
    let placed = match agent_pane(&app, &headers, &id) {
        Ok(p) => p,
        Err(no) => return *no,
    };
    // A board the reader removed is out of the agent's sight too (1.68).
    if board::shelf(std::path::Path::new(&placed.root))
        .removed
        .contains_key(&name)
    {
        return refused(anyhow::anyhow!(
            "the reader removed the board {name:?}; ask them to bring it back from Removed in its list"
        ));
    }
    board_read(&app, placed.root, placed.desk_id, name, q.since, Some(id)).await
}

/// The page's read of a board, for the Board view.
pub(crate) async fn desk_board(
    State(app): S,
    headers: HeaderMap,
    Path((id, name)): Path<(i64, String)>,
    Query(q): Query<std::collections::HashMap<String, String>>,
) -> Response {
    if let Some(no) = refuse_desk(&app, &headers, &q) {
        return no;
    }
    let Ok(Some(desk)) = app.store.desk(id) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    board_read(&app, desk.root, id, name, q.get("since").cloned(), None).await
}

#[derive(Deserialize)]
pub(crate) struct FrameBody {
    /// The frame whole. `null` hides it, through the hide route.
    pub(crate) html: String,
    #[serde(flatten)]
    pub(crate) size: board::Size,
}

/// `frame_write`: one frame, whole. The file, `board.json`, then a quiet
/// version in the store, told to the page as any document is.
pub(crate) async fn pane_frame_write(
    State(app): S,
    headers: HeaderMap,
    Path((id, name, frame)): Path<(String, String, String)>,
    Json(b): Json<FrameBody>,
) -> Response {
    let placed = match agent_pane(&app, &headers, &id) {
        Ok(p) => p,
        Err(no) => return *no,
    };
    let root = placed.root.clone();
    let (n, f) = (name.clone(), frame.clone());
    let wrote = tokio::task::spawn_blocking(move || {
        board::write(std::path::Path::new(&root), &n, &f, &b.html, b.size)
    })
    .await;
    let path = match wrote {
        Ok(Ok(p)) => p,
        Ok(Err(e)) => return refused(e),
        Err(e) => return err(anyhow::anyhow!("writing the frame: {e}")),
    };
    unseen(&path);
    let p = board::payload(std::path::Path::new(&placed.root), &name, &path, Some(&id));
    match receive_and_emit(&app, p).await {
        Ok(r) => {
            // Who drew it, for the window's "Claude made a board" (1.68).
            emit(
                &app,
                "board",
                json!({ "desk": placed.desk_id, "board": name, "by": format!("Claude in panel {}", placed.pane.slot) }),
            );
            (
                StatusCode::CREATED,
                Json(json!({
                    "board": name, "frame": frame, "doc": r.doc.id,
                    "same_version": r.existing,
                    "path": format!("{}/{name}/{frame}.html", board::DIR),
                })),
            )
                .into_response()
        }
        Err(no) => *no,
    }
}

#[derive(Deserialize)]
pub(crate) struct HideBody {
    #[serde(default = "yes")]
    pub(crate) hidden: bool,
}

fn yes() -> bool {
    true
}

/// A board moved -- a frame written, hidden, placed -- told as one `board`
/// event the open Board view reloads on. A frame's version is a `doc` event
/// as well, but a quiet one reaches the page's sidebar, not its desk.
fn board_moved(app: &App, desk: i64, name: &str) {
    emit(app, "board", json!({ "desk": desk, "board": name }));
}

/// `frame_write` with `html: null`: hidden, the file and every version kept.
pub(crate) async fn pane_frame_hide(
    State(app): S,
    headers: HeaderMap,
    Path((id, name, frame)): Path<(String, String, String)>,
    Json(b): Json<HideBody>,
) -> Response {
    let placed = match agent_pane(&app, &headers, &id) {
        Ok(p) => p,
        Err(no) => return *no,
    };
    match board::hide(std::path::Path::new(&placed.root), &name, &frame, b.hidden) {
        Ok(true) => {
            board_moved(&app, placed.desk_id, &name);
            Json(json!({ "frame": frame, "hidden": b.hidden, "kept": true })).into_response()
        }
        Ok(false) => no_board(&name),
        Err(e) => refused(e),
    }
}

#[derive(Deserialize)]
pub(crate) struct ArrangeBody {
    #[serde(default)]
    pub(crate) frames: Vec<board::Place>,
    #[serde(default)]
    pub(crate) name: Option<String>,
    /// The board's shared CSS, whole (1.67, `board.css`).
    #[serde(default)]
    pub(crate) css: Option<String>,
}

/// `board_arrange`: places, order, names; the board's name.
pub(crate) async fn pane_board_arrange(
    State(app): S,
    headers: HeaderMap,
    Path((id, name)): Path<(String, String)>,
    Json(b): Json<ArrangeBody>,
) -> Response {
    let placed = match agent_pane(&app, &headers, &id) {
        Ok(p) => p,
        Err(no) => return *no,
    };
    if let Some(css) = &b.css {
        if let Err(e) = board::set_css(std::path::Path::new(&placed.root), &name, css) {
            return refused(e);
        }
    }
    match board::arrange(
        std::path::Path::new(&placed.root),
        &name,
        &b.frames,
        b.name.as_deref(),
    ) {
        Ok(board) => {
            board_moved(&app, placed.desk_id, &name);
            Json(json!({ "board": board })).into_response()
        }
        Err(e) => refused(e),
    }
}

/// How long `frame_look` waits for a window's picture: under the 5 s the
/// agent's own call to the daemon is given (`client.rs`).
const LOOK_WAIT: std::time::Duration = std::time::Duration::from_secs(4);
/// The largest picture a window may post back, as base64.
pub(crate) const MAX_LOOK_BYTES: usize = 6 * 1024 * 1024;

type Looks = std::sync::Mutex<std::collections::HashMap<u64, tokio::sync::oneshot::Sender<String>>>;
static LOOKS: std::sync::OnceLock<Looks> = std::sync::OnceLock::new();
static LOOK_N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

fn looks() -> &'static Looks {
    LOOKS.get_or_init(Default::default)
}

/// `frame_look` (1.67): a window showing this desk draws the frame and posts
/// its picture back (`desk_frame_looked`); the agent gets it as an image.
/// The daemon has no browser of its own, so with no window on the desk, or
/// one that could not draw it, the answer is still the file and size to
/// render, as it was from 1.58.
pub(crate) async fn pane_frame_look(
    State(app): S,
    headers: HeaderMap,
    Path((id, name, frame)): Path<(String, String, String)>,
) -> Response {
    let placed = match agent_pane(&app, &headers, &id) {
        Ok(p) => p,
        Err(no) => return *no,
    };
    let dir = match board_dir(&placed.root, &name) {
        Ok(d) => d,
        Err(no) => return *no,
    };
    let b = board::read(&dir);
    let Some(f) = b.frames.iter().find(|f| f.id == frame) else {
        return no_board(&name);
    };
    let n = LOOK_N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let (tx, rx) = tokio::sync::oneshot::channel();
    looks().lock().unwrap().insert(n, tx);
    emit(
        &app,
        "look",
        json!({ "desk": placed.desk_id, "board": name, "frame": frame, "n": n }),
    );
    let got = tokio::time::timeout(LOOK_WAIT, rx).await;
    looks().lock().unwrap().remove(&n);
    match got {
        Ok(Ok(png)) if !png.is_empty() => {
            return Json(json!({ "frame": frame, "w": f.w, "png": png })).into_response();
        }
        _ => {}
    }
    // 2.3: no window drew it now, but one did before: the picture kept.
    let kept = {
        let (app, root, dir, frame) =
            (app.clone(), placed.root.clone(), dir.clone(), frame.clone());
        let desk = placed.desk_id;
        tokio::task::spawn_blocking(move || {
            let (_, frames, _) = board::frames(&dir);
            let f = frames.iter().find(|f| f.frame.id == frame)?;
            let k = Drawn::of(&app, &root, desk, &dir, &frames).key(f)?;
            let pics = pics_dir(&app);
            crate::board_pic::height(&pics, &k)?;
            crate::board_pic::read(&pics, &k, 1).map(|b| crate::board_pic::base64(&b))
        })
        .await
        .ok()
        .flatten()
    };
    if let Some(png) = kept {
        return Json(json!({ "frame": frame, "w": f.w, "png": png, "kept": true })).into_response();
    }
    let file = dir.join(format!("{}.html", f.id));
    (
        StatusCode::NOT_IMPLEMENTED,
        Json(json!({
            "error": format!(
                "No snyvi window drew the frame: none is on this desk now, or the frame runs a script. Render {} at {} wide with your own browser (Playwright, or chromium --headless --screenshot --window-size={},{}) and read the picture.",
                file.display(), f.w, f.w, f.h
            ),
            "file": file, "w": f.w, "h": f.h,
        })),
    )
        .into_response()
}

#[derive(Deserialize)]
pub(crate) struct LookedBody {
    /// The picture, a PNG as base64; empty when the window could not draw it.
    #[serde(default)]
    pub(crate) png: String,
}

/// A window's picture of a frame, for the `frame_look` that asked (`n`). Only
/// a PNG is passed on, and only to a look still waiting.
pub(crate) async fn desk_frame_looked(
    State(app): S,
    headers: HeaderMap,
    Path((id, _board, n)): Path<(i64, String, u64)>,
    Query(q): Query<std::collections::HashMap<String, String>>,
    Json(b): Json<LookedBody>,
) -> Response {
    if let Some(no) = refuse_desk(&app, &headers, &q) {
        return no;
    }
    if !matches!(app.store.desk(id), Ok(Some(_))) {
        return StatusCode::NOT_FOUND.into_response();
    }
    // "iVBORw0KGgo" is a PNG's eight-byte signature in base64.
    let png = if b.png.starts_with("iVBORw0KGgo") && b.png.len() <= MAX_LOOK_BYTES {
        b.png
    } else {
        String::new()
    };
    match looks().lock().unwrap().remove(&n) {
        Some(tx) => {
            let _ = tx.send(png);
            StatusCode::NO_CONTENT.into_response()
        }
        None => StatusCode::GONE.into_response(),
    }
}

/// Sections' pictures at one size (2.3, `board_pic`), for the window's
/// `<img>`s: `?keys=` up to 64, comma between, answered in that order each
/// behind its length (`board_pic::pack`). A key names everything its picture
/// was drawn from, so an answer that has every picture asked never changes
/// and is kept by the browser for good; one that lacks any is not kept.
pub(crate) async fn desk_board_pics(
    State(app): S,
    headers: HeaderMap,
    Path((id, _board, level)): Path<(i64, String, u8)>,
    Query(q): Query<std::collections::HashMap<String, String>>,
) -> Response {
    if let Some(no) = refuse_desk(&app, &headers, &q) {
        return no;
    }
    if !matches!(app.store.desk(id), Ok(Some(_))) {
        return StatusCode::NOT_FOUND.into_response();
    }
    let keys = q.get("keys").cloned().unwrap_or_default();
    if keys.is_empty() || !crate::board_pic::valid_level(level) {
        return StatusCode::NOT_FOUND.into_response();
    }
    let dir = pics_dir(&app);
    let packed = tokio::task::spawn_blocking(move || {
        let keys: Vec<&str> = keys.split(',').collect();
        crate::board_pic::pack(&dir, &keys, level)
    })
    .await;
    match packed {
        Ok((body, all)) => (
            [
                (header::CONTENT_TYPE, "application/octet-stream"),
                (
                    header::CACHE_CONTROL,
                    if all {
                        "private, max-age=31536000, immutable"
                    } else {
                        "no-store"
                    },
                ),
                (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
            ],
            body,
        )
            .into_response(),
        Err(e) => err(anyhow::anyhow!("reading the pictures: {e}")),
    }
}

/// A window's picture of a section, one size a request: the PNG itself as
/// the body, and `h`, the section's measured height, with the last. Only for
/// a key this board has now: the daemon works the keys out again itself, so
/// a window cannot fill the folder with names of its own.
pub(crate) async fn desk_board_pic_put(
    State(app): S,
    headers: HeaderMap,
    Path((id, name, key, level)): Path<(i64, String, String, u8)>,
    Query(q): Query<std::collections::HashMap<String, String>>,
    body: axum::body::Bytes,
) -> Response {
    if let Some(no) = refuse_desk(&app, &headers, &q) {
        return no;
    }
    let Ok(Some(desk)) = app.store.desk(id) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let dir = match board_dir(&desk.root, &name) {
        Ok(d) => d,
        Err(no) => return *no,
    };
    let h = q.get("h").and_then(|h| h.parse::<u32>().ok());
    let held = app.clone();
    let kept = tokio::task::spawn_blocking(move || {
        let (_, frames, _) = board::frames(&dir);
        let drawn = Drawn::of(&held, &desk.root, id, &dir, &frames);
        if !frames
            .iter()
            .any(|f| drawn.key(f).as_deref() == Some(key.as_str()))
        {
            anyhow::bail!("no section of this board has that picture now");
        }
        crate::board_pic::write(&pics_dir(&held), &key, level, &body, h)
    })
    .await;
    match kept {
        Ok(Ok(())) => StatusCode::NO_CONTENT.into_response(),
        Ok(Err(e)) => refused(e),
        Err(e) => err(anyhow::anyhow!("keeping the picture: {e}")),
    }
}

/// The reader hides a section, or shows it again (1.67): the same flag the
/// agent's hide sets, the file and every version kept.
pub(crate) async fn desk_frame_hide(
    State(app): S,
    headers: HeaderMap,
    Path((id, name, frame)): Path<(i64, String, String)>,
    Query(q): Query<std::collections::HashMap<String, String>>,
    Json(b): Json<HideBody>,
) -> Response {
    if let Some(no) = refuse_desk(&app, &headers, &q) {
        return no;
    }
    let Ok(Some(desk)) = app.store.desk(id) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    match board::hide(std::path::Path::new(&desk.root), &name, &frame, b.hidden) {
        Ok(true) => {
            board_moved(&app, id, &name);
            Json(json!({ "frame": frame, "hidden": b.hidden, "kept": true })).into_response()
        }
        Ok(false) => no_board(&name),
        Err(e) => refused(e),
    }
}

/// A section's versions, oldest first (1.67): each a document the window
/// can draw in the section's place, so "v2 of 3" opens.
pub(crate) async fn desk_frame_versions(
    State(app): S,
    headers: HeaderMap,
    Path((id, name, frame)): Path<(i64, String, String)>,
    Query(q): Query<std::collections::HashMap<String, String>>,
) -> Response {
    if let Some(no) = refuse_desk(&app, &headers, &q) {
        return no;
    }
    let Ok(Some(desk)) = app.store.desk(id) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let dir = match board_dir(&desk.root, &name) {
        Ok(d) => d,
        Err(no) => return *no,
    };
    let Some(path) = board::frame_file(&dir, &frame) else {
        return no_board(&name);
    };
    let project = crate::receive::desk_project(&desk.root).0;
    let sp = path.to_string_lossy().into_owned();
    let mut all = match app.store.latest_for_path(&project, &sp) {
        Ok(Some(d)) => app.store.history(d.project_id, &sp).unwrap_or_default(),
        _ => Vec::new(),
    };
    all.reverse();
    let versions: Vec<serde_json::Value> = all
        .iter()
        .map(|d| json!({ "doc": d.id, "at": d.received_at }))
        .collect();
    Json(json!({ "frame": frame, "versions": versions })).into_response()
}

/// `board_export`: one HTML page of every shown frame, in order, written
/// beside the boards as `design/<board>.html` (not in the board's folder,
/// where it would be a frame).
pub(crate) async fn pane_board_export(
    State(app): S,
    headers: HeaderMap,
    Path((id, name)): Path<(String, String)>,
) -> Response {
    let placed = match agent_pane(&app, &headers, &id) {
        Ok(p) => p,
        Err(no) => return *no,
    };
    let dir = match board_dir(&placed.root, &name) {
        Ok(d) => d,
        Err(no) => return *no,
    };
    let b = board::read(&dir);
    let title = if b.name.is_empty() {
        name.clone()
    } else {
        b.name
    };
    let html = board::export(&dir, &title);
    let Some(out) = dir.parent().map(|d| d.join(format!("{name}.html"))) else {
        return no_board(&name);
    };
    match std::fs::write(&out, html.as_bytes()) {
        Ok(()) => Json(json!({ "path": out, "bytes": html.len() })).into_response(),
        Err(e) => err(anyhow::anyhow!("writing {}: {e}", out.display())),
    }
}

/// `read_focus`: where the reader is in this pane's desk's view, or null.
pub(crate) async fn pane_focus(
    State(app): S,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Response {
    let placed = match agent_pane(&app, &headers, &id) {
        Ok(p) => p,
        Err(no) => return *no,
    };
    let now = crate::store::now();
    let f = app.focus.get(placed.desk_id).filter(|f| f.fresh(now));
    Json(json!({
        "focus": f,
        "line": f.as_ref().map(|f| f.line()),
    }))
    .into_response()
}

#[derive(Deserialize)]
pub(crate) struct FocusBody {
    pub(crate) view: String,
    #[serde(default)]
    pub(crate) path: String,
    #[serde(default)]
    pub(crate) items: Vec<String>,
}

/// The open view says where the reader is. `panels` clears it. A change is
/// told as a `desk` event, so a second window agrees.
pub(crate) async fn set_desk_focus(
    State(app): S,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Query(q): Query<std::collections::HashMap<String, String>>,
    Json(b): Json<FocusBody>,
) -> Response {
    if let Some(no) = refuse_desk(&app, &headers, &q) {
        return no;
    }
    if !matches!(app.store.desk(id), Ok(Some(_))) {
        return StatusCode::NOT_FOUND.into_response();
    }
    let f = crate::focus::Focus::from_page(&b.view, &b.path, &b.items, crate::store::now());
    if f.is_none() && b.view != "panels" {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": "a focus is folder, board:<name> or panels" })),
        )
            .into_response();
    }
    if app.focus.set(id, f.clone()) {
        emit(&app, "focus", json!({ "desk": id, "focus": f }));
    }
    Json(json!({ "focus": f })).into_response()
}

#[derive(Deserialize)]
pub(crate) struct ViewBody {
    view: String,
    #[serde(default)]
    path: String,
}

/// `open_view` (1.60, plan 586c0491b6): a view of the pane's own desk opened
/// on the reader's screen -- the panels, its folder (at a file in it), its
/// page or one of its boards -- by an agent the reader said yes to; its tool
/// says to ask first, every time. It is a view and only that: nothing is
/// typed, run or sent, and the token still mints no capability. Only while
/// a page shows that desk: anywhere else nothing opens, and the agent is
/// told so. The page opens it (`view`, 25-views.js), once the reader has
/// stopped typing.
pub(crate) async fn pane_open_view(
    State(app): S,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(b): Json<ViewBody>,
) -> Response {
    let placed = match agent_pane(&app, &headers, &id) {
        Ok(p) => p,
        Err(no) => return *no,
    };
    let root = std::path::Path::new(&placed.root);
    let view = b.view.trim();
    let known = matches!(view, "panels" | "folder")
        || (view.starts_with("board:") && board::views(root).iter().any(|v| v == view));
    if !known {
        return refused(anyhow::anyhow!(
            "a view is panels, folder, or board:<name> for a board this desk has"
        ));
    }
    let path = b.path.trim().trim_start_matches("./");
    if !path.is_empty() {
        let rel = std::path::Path::new(path);
        if view != "folder" {
            return refused(anyhow::anyhow!("a path goes with the folder view only"));
        }
        if !rel
            .components()
            .all(|c| matches!(c, std::path::Component::Normal(_)))
        {
            return refused(anyhow::anyhow!(
                "a path is a file's, relative to the desk's folder, with no .."
            ));
        }
        if !root.join(rel).is_file() {
            return (
                StatusCode::NOT_FOUND,
                Json(json!({ "error": format!("there is no file {path} in the desk's folder") })),
            )
                .into_response();
        }
    }
    if !in_view(&app, Some(placed.desk_id)) {
        return Json(json!({
            "opened": false,
            "line": format!("The user is not looking at the desk {} now, so nothing opened. Say in your reply what you wanted to show them.", placed.desk_name),
        }))
        .into_response();
    }
    let by = format!("Claude in panel {}", placed.pane.slot);
    emit(
        &app,
        "view",
        json!({ "desk": placed.desk_id, "view": view, "path": path, "by": by, "pane": placed.pane.id }),
    );
    let at = if path.is_empty() {
        String::new()
    } else {
        format!(" at {path}")
    };
    Json(json!({
        "opened": true,
        "line": format!("Opened {view}{at} on the user's desk; they go back with Panels in the desk's head, or Esc. read_desk's focus says where they are."),
    }))
    .into_response()
}

/// Each desk's views, for the desks list: Folder always, then one per
/// board in its folder (`board::views`).
pub(crate) fn views_by_desk(desks: &[crate::desk::Desk]) -> serde_json::Value {
    let mut m = serde_json::Map::new();
    for d in desks {
        m.insert(
            d.id.to_string(),
            json!(board::views(std::path::Path::new(&d.root))),
        );
    }
    serde_json::Value::Object(m)
}

/// `board_read` with no board named: the boards this pane's desk has, by
/// folder name, title and how many sections each shows.
pub(crate) async fn pane_boards(
    State(app): S,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Response {
    let placed = match agent_pane(&app, &headers, &id) {
        Ok(p) => p,
        Err(no) => return *no,
    };
    Json(json!({ "boards": board::boards(std::path::Path::new(&placed.root)) })).into_response()
}

#[derive(Deserialize)]
pub(crate) struct NewBoardBody {
    pub(crate) name: String,
}

/// The reader's New board (1.62): an empty `design/<slug>/board.json` with
/// its name, so a board can be made before anything is drawn on it. The
/// desks list hears of it through the `board` event, as of any board moved.
pub(crate) async fn desk_board_new(
    State(app): S,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Query(q): Query<std::collections::HashMap<String, String>>,
    Json(b): Json<NewBoardBody>,
) -> Response {
    if let Some(no) = refuse_desk(&app, &headers, &q) {
        return no;
    }
    let Ok(Some(desk)) = app.store.desk(id) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let name = b.name.clone();
    let made =
        tokio::task::spawn_blocking(move || board::create(std::path::Path::new(&desk.root), &name))
            .await;
    match made {
        Ok(Ok(board)) => {
            board_moved(&app, id, &board);
            (
                StatusCode::CREATED,
                Json(json!({ "board": board, "name": b.name.trim() })),
            )
                .into_response()
        }
        Ok(Err(e)) => refused(e),
        Err(e) => err(anyhow::anyhow!("making the board: {e}")),
    }
}

/// The reader names a board (1.62): its title in `board.json`, the folder
/// kept, so every route and tool still finds it by the same name.
pub(crate) async fn desk_board_name(
    State(app): S,
    headers: HeaderMap,
    Path((id, board_id)): Path<(i64, String)>,
    Query(q): Query<std::collections::HashMap<String, String>>,
    Json(b): Json<NewBoardBody>,
) -> Response {
    if let Some(no) = refuse_desk(&app, &headers, &q) {
        return no;
    }
    let Ok(Some(desk)) = app.store.desk(id) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    if b.name.trim().is_empty() {
        return refused(anyhow::anyhow!("a board needs a name"));
    }
    match board::arrange(
        std::path::Path::new(&desk.root),
        &board_id,
        &[],
        Some(&b.name),
    ) {
        Ok(read) => {
            board_moved(&app, id, &board_id);
            Json(json!({ "board": board_id, "name": read.name })).into_response()
        }
        Err(e) => refused(e),
    }
}

/// The one document a board's sections are drawn in (1.62, docs/BOARD.md):
/// the runtime, inlined under a nonce made for this answer, so the only
/// script that runs in it is snyvi's. The Board view loads it in a
/// sandboxed iframe (an opaque origin: no capability, no cookie, nothing of
/// the page's) and posts the sections in; each is a shadow root there.
/// Nothing of a desk is in it, so it is open to this host like an asset.
pub(crate) async fn board_frame(State(app): S) -> Response {
    let mut n = [0u8; 16];
    if getrandom::fill(&mut n).is_err() {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    }
    let nonce: String = n.iter().map(|b| format!("{b:02x}")).collect();
    let js = app
        .ui
        .text("board-frame.js", super::assets::BOARD_FRAME_JS)
        .replace("</script", "<\\/script");
    let page = format!(
        "<!doctype html><html><head><meta charset=\"utf-8\"><title>board</title></head><body><script nonce=\"{nonce}\">{js}</script></body></html>"
    );
    // Sections may show pictures and fonts from anywhere, as an HTML
    // document may; they reach nothing (`connect-src 'none'`), submit
    // nothing, and run no script but the runtime's -- an inline handler or
    // a `javascript:` link in a section is refused by the nonce.
    let csp = format!(
        "default-src 'none'; script-src 'nonce-{nonce}'; style-src 'unsafe-inline' https:; img-src data: blob: https: http://127.0.0.1:*; font-src data: https:; media-src data: blob: https:; connect-src 'none'; form-action 'none'; base-uri 'none'; frame-ancestors 'self'"
    );
    let mut h = HeaderMap::new();
    if let Ok(v) = HeaderValue::from_str(&csp) {
        h.insert(header::CONTENT_SECURITY_POLICY, v);
    }
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    h.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    (h, Html(page)).into_response()
}

/// Each desk's boards by name, for the desks list beside `views`: what the
/// menu and the switcher call a board (`board.json`'s name, else its folder).
pub(crate) fn boards_by_desk(desks: &[crate::desk::Desk]) -> serde_json::Value {
    let mut m = serde_json::Map::new();
    for d in desks {
        m.insert(
            d.id.to_string(),
            json!(board::boards(std::path::Path::new(&d.root))),
        );
    }
    serde_json::Value::Object(m)
}

/// Each desk's removed boards (1.68), for the boards list's Removed (n) and
/// ⋯ → Recently closed: the latest first, each with when.
pub(crate) fn removed_by_desk(desks: &[crate::desk::Desk]) -> serde_json::Value {
    let mut m = serde_json::Map::new();
    for d in desks {
        let r = board::removed_boards(std::path::Path::new(&d.root));
        if !r.is_empty() {
            m.insert(d.id.to_string(), json!(r));
        }
    }
    serde_json::Value::Object(m)
}

#[derive(Deserialize)]
pub(crate) struct RemoveBody {
    #[serde(default = "yes")]
    pub(crate) removed: bool,
}

/// The reader removes a board from view, or brings it back (1.68): a mark
/// in `design/boards.json`, the folder, its files and every version kept.
/// The window's alone: an agent has no route to it, and no tool.
pub(crate) async fn desk_board_remove(
    State(app): S,
    headers: HeaderMap,
    Path((id, board_id)): Path<(i64, String)>,
    Query(q): Query<std::collections::HashMap<String, String>>,
    Json(b): Json<RemoveBody>,
) -> Response {
    if let Some(no) = refuse_desk(&app, &headers, &q) {
        return no;
    }
    let Ok(Some(desk)) = app.store.desk(id) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    match board::remove(std::path::Path::new(&desk.root), &board_id, b.removed) {
        Ok(true) => {
            board_moved(&app, id, &board_id);
            Json(json!({ "board": board_id, "removed": b.removed, "kept": true })).into_response()
        }
        Ok(false) => no_board(&board_id),
        Err(e) => refused(e),
    }
}

#[derive(Deserialize)]
pub(crate) struct OrderBody {
    #[serde(default)]
    pub(crate) order: Vec<String>,
}

/// The reader's order of a desk's boards (1.68), whole, by folder name.
pub(crate) async fn desk_boards_order(
    State(app): S,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Query(q): Query<std::collections::HashMap<String, String>>,
    Json(b): Json<OrderBody>,
) -> Response {
    if let Some(no) = refuse_desk(&app, &headers, &q) {
        return no;
    }
    let Ok(Some(desk)) = app.store.desk(id) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let root = std::path::Path::new(&desk.root);
    match board::order(root, &b.order) {
        Ok(()) => {
            emit(&app, "board", json!({ "desk": id, "board": "" }));
            let ids: Vec<String> = board::boards(root).into_iter().map(|b| b.id).collect();
            Json(json!({ "order": ids })).into_response()
        }
        Err(e) => refused(e),
    }
}
