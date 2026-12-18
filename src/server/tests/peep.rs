//! Peep (2.1): a file opens only inside a desk's folder, a panel's screen
//! is read as text, and Reply asks for words and a panel that is there.

use super::*;

fn post(leaves: &Leaves, uri: &str, body: serde_json::Value) -> axum::http::Request<Body> {
    axum::http::Request::builder()
        .method("POST")
        .uri(uri)
        .header("host", &leaves.host)
        .header("origin", &leaves.origin)
        .header(CAPABILITY_HEADER, &leaves.cap)
        .header("content-type", "application/json")
        .body(Body::from(body.to_string()))
        .unwrap()
}

/// A file named in a row (D5): from a desk with no panel, a word resolves
/// under that desk's folder, and a path outside every desk's folder is
/// refused, though it is there.
#[tokio::test]
async fn a_peeped_file_opens_only_inside_a_desks_folder() {
    let desk_dir = crate::store::tempdir::Dir::new("snyvi-peep-desk");
    std::fs::create_dir_all(desk_dir.path.join("src")).unwrap();
    std::fs::write(desk_dir.path.join("src/main.rs"), "fn main() {}\n").unwrap();
    let away = crate::store::tempdir::Dir::new("snyvi-peep-away");
    std::fs::write(away.path.join("secret.txt"), "no\n").unwrap();
    let root = desk_dir.path.to_string_lossy().into_owned();
    let at = std::sync::Mutex::new(0);
    let (_tmp, router, leaves) = gated_router_with("snyvi-peep-file", |store| {
        *at.lock().unwrap() = store.create_desk(&root, Some("ledger")).unwrap().id;
    });
    let desk = at.into_inner().unwrap();
    let ask = |word: String| {
        post(
            &leaves,
            "/api/resolve",
            serde_json::json!({ "word": word, "desk": desk, "open": true }),
        )
    };

    let r = router
        .clone()
        .oneshot(ask("src/main.rs".into()))
        .await
        .unwrap();
    assert_eq!(r.status(), StatusCode::OK);
    let bytes = axum::body::to_bytes(r.into_body(), 8192).await.unwrap();
    let j: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(j["rel"], "src/main.rs", "{j}");

    let out = away.path.join("secret.txt").to_string_lossy().into_owned();
    let r = router.clone().oneshot(ask(out)).await.unwrap();
    assert_eq!(r.status(), StatusCode::FORBIDDEN);
}

/// A panel that is not there: no screen to glance at, nothing to say to;
/// and a Reply with no words is refused before a panel is looked for.
#[tokio::test]
async fn a_peep_asks_for_a_panel_that_is_there_and_words_to_say() {
    let (_tmp, router, leaves) = gated_router("snyvi-peep-pane");
    let get = axum::http::Request::builder()
        .uri("/api/panes/nope/glance")
        .header("host", &leaves.host)
        .header("origin", &leaves.origin)
        .header(CAPABILITY_HEADER, &leaves.cap)
        .body(Body::empty())
        .unwrap();
    assert_eq!(
        router.clone().oneshot(get).await.unwrap().status(),
        StatusCode::NOT_FOUND
    );
    let say = |text: &str| {
        post(
            &leaves,
            "/api/panes/nope/say",
            serde_json::json!({ "text": text, "doc": "", "title": "", "quote": "" }),
        )
    };
    assert_eq!(
        router.clone().oneshot(say("  ")).await.unwrap().status(),
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        router
            .clone()
            .oneshot(say("yes, that one"))
            .await
            .unwrap()
            .status(),
        StatusCode::NOT_FOUND
    );
}
