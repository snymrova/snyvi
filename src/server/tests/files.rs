//! A document's file (2.10.0): shown in its folder when it is there, said to
//! be gone when it is not, and a copy of what snyvi kept either way.

use super::accounts::page;
use super::*;

/// Three documents and no desktop: one whose file is there, one whose file
/// is gone, one sent as text. What is opened is the document's own path and
/// never a word of the caller's.
#[tokio::test]
async fn show_in_files_says_which_of_the_three_it_is() {
    let dir = crate::store::tempdir::Dir::new("snyvi-files");
    let here = dir.path.join("here.html");
    std::fs::write(&here, "<p>here</p>").unwrap();
    let (here, gone) = (
        here.to_string_lossy().into_owned(),
        dir.path.join("gone.md").to_string_lossy().into_owned(),
    );
    let (_tmp, router, l) = gated_router_with("snyvi-files-app", |store| {
        for (id, path) in [
            ("here", Some(here.as_str())),
            ("gone", Some(&gone)),
            ("text", None),
        ] {
            store
                .insert(
                    id,
                    crate::store::NewDoc {
                        project_root: "/p",
                        project_name: "p",
                        workflow_key: "w",
                        workflow_title: "w",
                        title: "A page",
                        kind: crate::render::Kind::Markdown,
                        lang: None,
                        source_path: path,
                        branch: None,
                        origin: "mcp",
                        sender: "",
                        quiet: false,
                        session: "",
                        desk: None,
                        source: b"# kept",
                        staged: None,
                        search_body: "",
                        html: "<p>x</p>",
                    },
                )
                .unwrap();
        }
    });
    let ask = |body: serde_json::Value| {
        let (router, l) = (&router, &l);
        async move {
            let (s, b) = page(router, l, "POST", "/api/reveal", Some(body)).await;
            (
                s,
                serde_json::from_str::<serde_json::Value>(&b).unwrap_or_default(),
            )
        }
    };
    let (s, j) = ask(serde_json::json!({ "doc": "here", "look": true })).await;
    assert_eq!((s, j.get("gone")), (StatusCode::OK, None), "{j}");
    let (s, j) = ask(serde_json::json!({ "doc": "gone" })).await;
    assert_eq!((s, &j["gone"]), (StatusCode::OK, &serde_json::json!(gone)));
    assert_eq!(j["name"], "gone.md");
    let (_, j) = ask(serde_json::json!({ "doc": "text" })).await;
    assert!(j["gone"].is_null() && j["name"] == "a-page.md", "{j}");
    // A path from the page is no document, and names nothing.
    let (s, _) = ask(serde_json::json!({ "doc": here })).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
    let (s, _) = ask(serde_json::json!({ "path": here })).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
}

/// Saved beside what is there, never over it, under the file's own name.
#[test]
fn a_copy_is_never_saved_over_a_file() {
    let dir = crate::store::tempdir::Dir::new("snyvi-copy");
    let src = dir.path.join("k.src");
    std::fs::write(&src, "kept").unwrap();
    std::fs::write(dir.path.join("plan.md"), "the reader's").unwrap();
    let at = super::super::save_new(&src, &dir.path, "plan.md").unwrap();
    assert_eq!(at, dir.path.join("plan-2.md"));
    assert_eq!(std::fs::read_to_string(&at).unwrap(), "kept");
    let there = std::fs::read_to_string(dir.path.join("plan.md")).unwrap();
    assert_eq!(there, "the reader's");
}
