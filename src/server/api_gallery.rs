//! A desk's gallery over HTTP (`crate::gallery`): an agent or a script
//! adds what a model made, the rail and the viewer read the outputs, the
//! reader picks one, and the files are served by their hash.
//!
//! Adding is the token's, and lands at once: until 1.79 a panel's first
//! add asked with a card, as a widget box did; a picture an agent made for
//! its own desk is no box taking room, so it asks nothing now. Each add is
//! a `gallery` event, which redraws the desk's Gallery section. Reading the
//! list and picking are the window's: they need the desk's capability. The
//! files are read as a document's blob is, by anyone on this host who has
//! the name, which is the hash of the bytes.

use super::*;
use crate::gallery;
use axum::body::Bytes;

/// What an add carries: the gallery's name (default `gallery`), the file,
/// and what is known about it. A `job` with no file is a tile being made;
/// the same job with a file fills it, with `failed` says why it did not.
/// Fields a 1.78 caller still sends (`lines`, `for`) are let by.
#[derive(Deserialize, Default)]
#[serde(default)]
pub(crate) struct AddBody {
    name: String,
    file: String,
    job: String,
    caption: String,
    model: String,
    prompt: String,
    cost: Option<f64>,
    poster: String,
    failed: String,
    /// The token's route: the desk it goes on.
    desk: Option<i64>,
    writer: String,
}

/// An add, read with a field sent as `null` taken as not sent: the CLI
/// sends every flag, given or not, and an agent's tool call may too.
fn read_add(body: &Bytes) -> Option<AddBody> {
    let mut v: serde_json::Value = serde_json::from_slice(body).ok()?;
    v.as_object_mut()?.retain(|_, x| !x.is_null());
    serde_json::from_value(v).ok()
}

fn refused(code: StatusCode, error: impl Into<String>) -> Response {
    (code, Json(json!({ "error": error.into() }))).into_response()
}

/// An agent in a panel adds to a gallery on its own desk (MCP
/// `add_to_gallery`).
pub(crate) async fn pane_add_gallery(
    State(app): S,
    headers: HeaderMap,
    Path(id): Path<String>,
    body: Bytes,
) -> Response {
    let placed = match agent_pane(&app, &headers, &id) {
        Ok(p) => p,
        Err(no) => return *no,
    };
    let Some(b) = read_add(&body) else {
        return refused(StatusCode::BAD_REQUEST, "not an output");
    };
    let writer = format!("panel {}", placed.pane.slot);
    add(&app, placed.desk_id, &id, &writer, b).await
}

/// A script adds to a gallery on a desk by its id (`snyvi gallery add`).
pub(crate) async fn add_gallery(State(app): S, headers: HeaderMap, body: Bytes) -> Response {
    if !authorized(&app, &headers) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    let Some(b) = read_add(&body) else {
        return refused(StatusCode::BAD_REQUEST, "not an output");
    };
    let Some(desk) = b.desk.filter(|d| *d > 0) else {
        return refused(
            StatusCode::BAD_REQUEST,
            "a gallery is on a desk: say which, by its id",
        );
    };
    if !app
        .store
        .desks()
        .map(|ds| ds.iter().any(|d| d.id == desk))
        .unwrap_or(false)
    {
        return refused(StatusCode::NOT_FOUND, format!("there is no desk {desk}"));
    }
    let writer = if b.writer.trim().is_empty() {
        "a script".to_string()
    } else {
        gallery::clip(&b.writer, 40)
    };
    add(&app, desk, "", &writer, b).await
}

/// Check, copy in, keep, and say: the one way both routes add. `pane` is
/// the panel's id, or empty for a script.
async fn add(app: &Arc<App>, desk: i64, pane: &str, writer: &str, b: AddBody) -> Response {
    let name = if b.name.trim().is_empty() {
        "gallery".to_string()
    } else {
        b.name.trim().to_string()
    };
    if !gallery::name_ok(&name) {
        return refused(
            StatusCode::BAD_REQUEST,
            "a gallery's name is lowercase letters, digits and dashes, at most 32",
        );
    }
    let job = gallery::clip(&b.job, gallery::JOB_CHARS);
    if b.file.trim().is_empty() && job.is_empty() {
        return refused(
            StatusCode::BAD_REQUEST,
            "an output needs its file, or a job to show it is being made",
        );
    }
    if b.file.contains("://") || b.poster.contains("://") {
        return refused(
            StatusCode::BAD_REQUEST,
            "a gallery takes a file on this machine, not a URL: download the output first",
        );
    }
    let cost = match b.cost {
        None => None,
        Some(c) => match gallery::micros(c) {
            Some(m) => Some(m),
            None => return refused(StatusCode::BAD_REQUEST, "cost is dollars, 0 or more"),
        },
    };
    let (stored, poster) = match copy_files(app, &b.file, &b.poster).await {
        Ok(x) => x,
        Err(no) => return *no,
    };
    let a = gallery::Add {
        job,
        stored,
        source: b.file.trim().to_string(),
        caption: gallery::clip(&b.caption, gallery::CAPTION_CHARS),
        model: gallery::clip(&b.model, gallery::MODEL_CHARS),
        prompt: gallery::clip(&b.prompt, gallery::PROMPT_CHARS),
        cost_micros: cost,
        poster,
        failed: gallery::clip(&b.failed, gallery::FAILED_CHARS),
        pane: pane.to_string(),
        writer: writer.to_string(),
    };
    let id = match app
        .store
        .clocked(|c, now| gallery::add(c, desk, &name, &a, now))
    {
        Ok(id) => id,
        Err(e) => return err(e),
    };
    let file = a
        .stored
        .as_ref()
        .map(|s| s.file.clone())
        .unwrap_or_default();
    emit(app, "gallery", json!({ "desk_id": desk, "id": id }));
    Json(json!({ "ok": true, "id": id, "desk": desk, "name": name, "file": file })).into_response()
}

/// The output and its poster copied in, before anything is kept: a clip
/// can be a gigabyte, so off the runtime's threads.
async fn copy_files(
    app: &Arc<App>,
    file: &str,
    poster: &str,
) -> Result<(Option<gallery::Stored>, Option<gallery::Stored>), Box<Response>> {
    let dir = app.paths.data_dir.join(gallery::DIR);
    let (file, poster) = (file.trim().to_string(), poster.trim().to_string());
    // Said before anything is copied, so a clip is not copied for nothing.
    if !poster.is_empty() && gallery::kind_of(&crate::render::ext_of(&poster)) != Some("image") {
        return Err(Box::new(refused(
            StatusCode::BAD_REQUEST,
            "the poster is a picture, a clip's first frame",
        )));
    }
    let copied = tokio::task::spawn_blocking(move || -> Result<_, String> {
        let stored = (!file.is_empty())
            .then(|| gallery::copy_in(&dir, std::path::Path::new(&file)))
            .transpose()
            .map_err(|e| e.to_string())?;
        let poster = (!poster.is_empty())
            .then(|| gallery::copy_in(&dir, std::path::Path::new(&poster)))
            .transpose()
            .map_err(|e| format!("the poster: {e}"))?;
        Ok((stored, poster))
    })
    .await;
    match copied {
        Ok(Ok(x)) => Ok(x),
        Ok(Err(why)) => Err(Box::new(refused(StatusCode::BAD_REQUEST, why))),
        Err(e) => Err(Box::new(err(anyhow::anyhow!(e)))),
    }
}

/// `GET /api/gallery?desk=&name=&all=`: a desk's outputs for its rail and
/// the viewer, newest first -- one gallery's with `name`, else all of the
/// desk's -- or with `all` every desk's, each with its desk's name; and the
/// desk's count, as the rail's head says it. The window's.
pub(crate) async fn list_gallery(
    State(app): S,
    headers: HeaderMap,
    Query(q): Query<std::collections::HashMap<String, String>>,
) -> Response {
    if let Some(no) = refuse_desk(&app, &headers, &q) {
        return no;
    }
    let desk: i64 = q.get("desk").and_then(|d| d.parse().ok()).unwrap_or(0);
    let name = q.get("name").map(String::as_str).unwrap_or("");
    let all = q.get("all").is_some_and(|a| a == "1");
    let r = app.store.clocked(|c, _| {
        let items = gallery::items(c, desk, name, all, gallery::LIST_MAX)?;
        let (n, cost) = gallery::totals(c, desk, name)?;
        Ok((items, n, gallery::count_label(n, cost)))
    });
    let desks: serde_json::Map<String, serde_json::Value> = app
        .store
        .desks()
        .unwrap_or_default()
        .into_iter()
        .map(|d| (d.id.to_string(), json!(d.name)))
        .collect();
    match r {
        Ok((items, n, count)) => {
            Json(json!({ "items": items, "desks": desks, "all": all, "total": n, "count": count }))
                .into_response()
        }
        Err(e) => err(e),
    }
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub(crate) struct PickBody {
    item: i64,
    line: String,
}

/// `POST /api/gallery/pick`: the reader picked an output, with a line. The
/// panel that added it hears it with its next prompt.
pub(crate) async fn pick_gallery(
    State(app): S,
    headers: HeaderMap,
    Query(q): Query<std::collections::HashMap<String, String>>,
    body: Bytes,
) -> Response {
    if let Some(no) = refuse_desk(&app, &headers, &q) {
        return no;
    }
    let b: PickBody = serde_json::from_slice(&body).unwrap_or_default();
    match app
        .store
        .clocked(|c, now| gallery::pick(c, b.item, &b.line, now))
    {
        Ok(Some(desk)) => {
            super::api_thread::threads_moved(&app, desk);
            Json(json!({ "ok": true })).into_response()
        }
        Ok(None) => refused(StatusCode::NOT_FOUND, "that output is not in a gallery"),
        Err(e) => err(e),
    }
}

/// `GET /gallery/{file}`: an output's bytes, by the name its hash gave it;
/// a clip a range at a time, so it seeks. What a name holds never changes.
pub(crate) async fn gallery_file(
    State(app): S,
    Path(file): Path<String>,
    req: HeaderMap,
) -> Response {
    if !gallery::file_name_ok(&file) {
        return StatusCode::NOT_FOUND.into_response();
    }
    let ext = crate::render::ext_of(&file);
    let mut headers = HeaderMap::new();
    if let Ok(v) =
        HeaderValue::from_str(mime_guess::from_ext(&ext).first_or_octet_stream().as_ref())
    {
        headers.insert(header::CONTENT_TYPE, v);
    }
    headers.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("private, max-age=31536000, immutable"),
    );
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    let at = app.paths.data_dir.join(gallery::DIR).join(&file);
    serve_file(&at, headers, &req).await
}
