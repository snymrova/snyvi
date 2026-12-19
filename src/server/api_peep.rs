//! 2.1: the window's side of a Peep (ui/peep.js, plan 356e300854): a panel's
//! screen as text, and the reader's reply typed into the agent in it (note
//! #269). Both a desk's: this page and a live capability (`refuse_desk`),
//! never the token, since a reply is input and only the reader's own may go.

use super::*;

/// The most a reply carries: a paragraph or two, not a document.
const SAY_CHARS: usize = 2000;

/// The desk a pane is on, or the answer that it is not one.
fn desk_of(app: &App, pane: &str) -> Result<i64, Box<Response>> {
    match app.store.clocked(|c, _| crate::desk::pane(c, pane)) {
        Ok(Some(p)) => Ok(p.desk_id),
        Ok(None) => Err(Box::new(StatusCode::NOT_FOUND.into_response())),
        Err(e) => Err(Box::new(err(e))),
    }
}

/// `GET /api/panes/{id}/glance`: what the panel shows now, as lines from
/// its foot, and whether something runs there. A Peep of a panel asks again
/// while it is open; a pane that is not live answers no lines.
pub(crate) async fn pane_glance(
    State(app): S,
    headers: HeaderMap,
    Path(id): Path<String>,
    Query(q): Query<std::collections::HashMap<String, String>>,
) -> Response {
    if let Some(no) = refuse_desk(&app, &headers, &q) {
        return no;
    }
    if let Err(no) = desk_of(&app, &id) {
        return *no;
    }
    let s = app.panes.status(&id);
    let lines = app.panes.glance(&id).unwrap_or_default();
    Json(json!({ "lines": lines, "running": s.running, "agent": s.agent })).into_response()
}

#[derive(Deserialize)]
pub(crate) struct SayBody {
    text: String,
    /// The document the reply was written under, when it was one.
    #[serde(default)]
    doc: String,
    #[serde(default)]
    title: String,
    /// What the reader selected in that document.
    #[serde(default)]
    quote: String,
}

/// `POST /api/panes/{id}/say`: the reader's own words, written in a Peep,
/// typed into the agent in that panel the way an answer is (`press`): only
/// into an agent's session at rest at its prompt, or not at all, and why.
/// What they selected in the document is never typed -- snyvi makes no input
/// from what it received -- it goes to the desk's focus, where `read_desk`
/// and the brief say it, and the line typed says where to look.
pub(crate) async fn pane_say(
    State(app): S,
    headers: HeaderMap,
    Path(id): Path<String>,
    Query(q): Query<std::collections::HashMap<String, String>>,
    Json(b): Json<SayBody>,
) -> Response {
    if let Some(no) = refuse_desk(&app, &headers, &q) {
        return no;
    }
    let text: String = b.text.trim().chars().take(SAY_CHARS).collect();
    if text.is_empty() {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": "a line of text" })),
        )
            .into_response();
    }
    let desk = match desk_of(&app, &id) {
        Ok(d) => d,
        Err(no) => return *no,
    };
    let doc = b.doc.trim();
    let doc = if !doc.is_empty() && doc.len() <= 64 && doc.chars().all(|c| c.is_ascii_hexdigit()) {
        doc
    } else {
        ""
    };
    let focus = crate::focus::Focus::reading(doc, &b.title, &b.quote, crate::store::now());
    let about = match (doc.is_empty(), focus.is_some()) {
        (true, _) => String::new(),
        (false, true) => {
            format!(" about the document {doc} (the part I selected is in read_desk's focus)")
        }
        (false, false) => format!(" about the document {doc}"),
    };
    if let Some(f) = focus {
        if app.focus.set(desk, Some(f.clone())) {
            emit(&app, "focus", json!({ "desk": desk, "focus": f }));
        }
    }
    let mut lines = vec![format!("Reply in snyvi{about}:")];
    lines.extend(text.lines().map(str::to_string));
    Json(super::press::reply(&app, desk, &id, &lines)).into_response()
}
