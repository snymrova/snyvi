//! add_to_gallery: what an image or a video model made, as a tile in the
//! desk's Gallery, under its rail's sections (`crate::gallery`). It was one
//! of the widget tools until 1.79; the widgets went and it stayed.

use super::{said, Session};
use crate::client;
use serde_json::{json, Value};

const GALLERY: &str = "Show what an image or video model made as a tile in this desk's gallery, where the user opens, compares and \
picks; their pick comes back with your next prompt. `file` is a picture or clip on this machine: download a \
model's output first, never pass a URL. For a slow model, call first with a `job` and no file, then again \
with the same job and the file, or `failed`. Give `caption`, `model`, `prompt` and `cost` when known. Not \
for screenshots or documents.";

pub(super) fn specs() -> Vec<Value> {
    vec![json!({
        "name": "add_to_gallery", "title": "Add to the gallery", "description": GALLERY,
        "inputSchema": { "type": "object", "properties": {
            "file": { "type": "string", "description": "The output: an absolute path (a relative one is read from this session's folder)." },
            "job": { "type": "string", "description": "Your id for one output, to show it being made before the file is there, and to fill it." },
            "caption": { "type": "string", "description": "A few words." },
            "model": { "type": "string" },
            "prompt": { "type": "string" },
            "cost": { "type": "number", "minimum": 0, "description": "In dollars." },
            "poster": { "type": "string", "description": "A clip's first frame, a picture's path." },
            "failed": { "type": "string", "description": "Why the job made nothing." },
            "name": { "type": "string", "description": "The gallery's name, default gallery. Lowercase letters, digits and dashes." }
        }, "additionalProperties": false },
        "annotations": { "readOnlyHint": false, "destructiveHint": false, "idempotentHint": false, "openWorldHint": false }
    })]
}

impl Session {
    pub(super) fn add_to_gallery(&self, args: &Value) -> Value {
        let Some(p) = self.pane.as_deref() else {
            return said(
                "This session is not running in a snyvi desk, so there is no gallery to add to.",
                true,
            );
        };
        let mut body = args.clone();
        // The daemon reads the file; a path relative to this session means
        // nothing to it.
        for k in ["file", "poster"] {
            if let Some(f) = args
                .get(k)
                .and_then(Value::as_str)
                .filter(|f| !f.trim().is_empty())
            {
                let path = std::path::Path::new(f.trim());
                if path.is_relative() && !f.contains("://") {
                    if let Some(cwd) = self.cwd.as_deref() {
                        body[k] = json!(std::path::Path::new(cwd).join(path).to_string_lossy());
                    }
                }
            }
        }
        match client::pane_thread(&self.paths, p, "gallery", body) {
            Ok(v) => {
                let failed = args
                    .get("failed")
                    .and_then(Value::as_str)
                    .is_some_and(|f| !f.trim().is_empty());
                let no_file = args
                    .get("file")
                    .and_then(Value::as_str)
                    .is_none_or(|f| f.trim().is_empty());
                let then = if failed {
                    ", marked as failed with why"
                } else if no_file {
                    ", shown as being made: add the same job with its file when it is done"
                } else {
                    ""
                };
                said(
                    format!("In the gallery as output #{}{then}.", v["id"]),
                    false,
                )
            }
            Err(e) => said(
                format!("snyvi did not take it, and kept nothing: {e}"),
                true,
            ),
        }
    }

    /// `set_widget`, `propose_widget` and `read_widgets`, from a session
    /// started before 1.79: the widgets went, so nothing is shown or
    /// proposed, and the agent is told where a figure goes now.
    pub(super) fn widget_gone(&self, _args: &Value) -> Value {
        said(
            "Widgets are gone: a figure kept in view is a number on the organization's dashboard now.",
            true,
        )
    }
}
