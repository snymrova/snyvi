//! What is left of an organization's page (2.6): its About, one file the
//! reader writes and a session is handed.

use super::*;

async fn call(
    router: &Router,
    l: &Leaves,
    body: Option<serde_json::Value>,
    at: &str,
) -> (StatusCode, serde_json::Value) {
    let req = axum::http::Request::builder()
        .method(if body.is_some() { "POST" } else { "GET" })
        .uri(at)
        .header("host", l.host.as_str())
        .header("origin", l.origin.as_str())
        .header(CAPABILITY_HEADER, l.cap.as_str())
        .header("content-type", "application/json")
        .body(body.map_or(Body::empty(), |b| Body::from(b.to_string())))
        .unwrap();
    let resp = router.clone().oneshot(req).await.unwrap();
    let status = resp.status();
    let bytes = axum::body::to_bytes(resp.into_body(), 1 << 20)
        .await
        .unwrap();
    (status, serde_json::from_slice(&bytes).unwrap_or_default())
}

/// Written and read back; a save over a file that changed since the reader
/// was shown it is refused and writes nothing.
#[tokio::test]
async fn about_is_written_by_the_reader_and_never_over_a_newer_file() {
    let (_tmp, router, l) = gated_router("org-about");
    let (s, made) = call(
        &router,
        &l,
        Some(serde_json::json!({ "name": "OhMyDog" })),
        "/api/orgs",
    )
    .await;
    assert!(s.is_success(), "{s} {made}");
    let at = format!("/api/orgs/{}/about", made["org"]["id"]);

    let (s, v) = call(&router, &l, None, &at).await;
    assert_eq!((s, v["text"].as_str()), (StatusCode::OK, Some("")));

    let mine = serde_json::json!({ "text": "We walk dogs.", "was": "" });
    assert_eq!(call(&router, &l, Some(mine), &at).await.0, StatusCode::OK);
    let (_, v) = call(&router, &l, None, &at).await;
    assert_eq!(v["text"], "We walk dogs.\n");
    let file = std::path::PathBuf::from(v["file"].as_str().unwrap());
    assert!(file.ends_with("about.md") && file.is_file());

    std::fs::write(&file, "Written in an editor.\n").unwrap();
    let stale = serde_json::json!({ "text": "Mine.", "was": "We walk dogs.\n" });
    assert_eq!(
        call(&router, &l, Some(stale), &at).await.0,
        StatusCode::CONFLICT
    );
    assert_eq!(
        std::fs::read_to_string(&file).unwrap(),
        "Written in an editor.\n"
    );
}

/// A link is told whose it is (2.7), so the window program can hand it to
/// that organization's window: a desk's, a document's by the desk it came
/// from, and nobody's for what every window has.
#[tokio::test]
async fn a_link_says_which_organizations_window_it_belongs_in() {
    let (_tmp, router, l) = gated_router("org-link");
    let desk = serde_json::json!({ "name": "walks" });
    let (s, made) = call(&router, &l, Some(desk), "/api/desks").await;
    assert!(s.is_success(), "{s} {made}");
    let desk = made["desk"]["id"].as_i64().unwrap();
    let org = serde_json::json!({ "name": "OhMyDog", "desks": [desk] });
    let (s, made) = call(&router, &l, Some(org), "/api/orgs").await;
    assert!(s.is_success(), "{s} {made}");
    let org = made["org"]["id"].as_i64().unwrap();

    let of = |path: String| {
        let (router, l) = (&router, &l);
        async move {
            let (s, h) = call(router, l, None, &format!("/api/health?for={path}")).await;
            assert_eq!(s, StatusCode::OK);
            h["for_org"].as_i64()
        }
    };
    assert_eq!(of(format!("/desk/{desk}")).await, Some(org));
    assert_eq!(of(format!("/desk/{desk}%23onyou")).await, Some(org));
    for none in ["/", "/desk/99999", "/desk/x", "/d/nosuch", "/inbox", ""] {
        assert_eq!(of(none.into()).await, None, "{none}");
    }
    let (s, h) = call(&router, &l, None, "/api/health").await;
    assert_eq!(
        (s, &h["for_org"]),
        (StatusCode::OK, &serde_json::Value::Null)
    );
}
