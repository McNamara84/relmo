//! The vocabulary of the multi-scale laboratories comes with RELMO and can be updated.

mod support;

use std::fs;
use std::path::Path;

use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use relmo_server::app;
use serde_json::{Value, json};
use support::{API_KEY, Folder, Upstream};
use tower::ServiceExt;

const FILE: &str = "thesauri/msl-vocabularies.json";

fn save(directory: &Path, version: &str) {
    let id = format!("https://epos-msl.uu.nl/voc/materials/{version}/");
    let content = json!({
        "lastUpdated": "2026-01-25 10:38:53",
        "data": [{ "id": id, "text": "Material" }],
    });
    fs::create_dir_all(directory.join("thesauri")).unwrap();
    fs::write(directory.join(FILE), content.to_string()).unwrap();
}

async fn get(app: &Router, address: &str) -> (StatusCode, Value) {
    let request = Request::get(address).header("X-API-Key", API_KEY);
    let request = request.body(Body::empty()).unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let body = response.into_body().collect().await.unwrap().to_bytes();
    (status, serde_json::from_slice(&body).unwrap_or_default())
}

/// The version that the browser gets.
async fn delivered(app: &Router) -> String {
    let (_, file) = get(app, &format!("/data/{FILE}")).await;
    let id = file["data"][0]["id"].as_str().unwrap();
    id.split('/').rev().nth(1).unwrap().to_owned()
}

#[tokio::test]
async fn the_latest_version_counts() {
    let upstream = Upstream::start().await;
    let folder = Folder::new();
    let updated = folder.0.join("storage/cache/data");
    save(&updated, "1.9");
    save(&folder.0.join("data"), "1.10");

    // RELMO brings a later version along than the one from the last update.
    let app_with_own = app(folder.settings(&upstream)).unwrap();
    assert_eq!(delivered(&app_with_own).await, "1.10");
    assert!(!updated.join(FILE).exists());

    save(&folder.0.join("data"), "1.3");
    let app_with_update = app(folder.settings(&upstream)).unwrap();
    upstream.change("withNewVocabulary");
    let (status, answer) = get(&app_with_update, "/api/v2/update/vocabs/msl").await;
    assert_eq!(
        (status, &answer["version"]),
        (StatusCode::OK, &json!("1.4"))
    );
    assert_eq!(delivered(&app_with_update).await, "1.4");

    // Files name the date of this version only.
    let (_, start) = get(&app_with_update, "/api/form/start").await;
    assert_eq!(start["export"]["mslVersion"], "1.4");

    // While the latest version cannot be read, an older one is no replacement.
    save(&updated, "1.5");
    upstream.change("withDamagedVocabulary");
    let (status, _) = get(&app_with_update, "/api/v2/update/vocabs/msl").await;
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(delivered(&app_with_update).await, "1.5");
}
