//! Updates and state of the lists. All of this needs the API key.

use std::sync::Arc;

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use jiff::{Timestamp, ZonedDateTime};
use serde_json::{Map, Value, json};

use super::{Administrator, failure};
use crate::ernie::{Ernie, rfc3339};
use crate::server::Server;

pub fn routes() -> Router<Arc<Server>> {
    Router::new()
        .route("/admin/cache/status", get(status))
        .route("/admin/cache/refresh", post(refresh))
        .route("/update/ror", get(update_organisations))
        .route("/update/crossref", get(update_funders))
        .route("/update/timezones", get(update_timezones))
        .route("/update/vocabs/msl", get(update_msl_vocabulary))
}

fn without_ernie() -> Response {
    let answer = json!({ "success": false, "message": "ERNIE service is not configured" });
    (StatusCode::BAD_REQUEST, Json(answer)).into_response()
}

/// The state of all lists in the order of ELMO.
async fn states(ernie: &Ernie) -> Map<String, Value> {
    let lists = ernie.status().await.into_iter();
    let licenses = ernie.licenses.status().await.into_iter();
    lists
        .map(|(name, state)| (name, json!(state)))
        .chain(licenses.map(|(name, state)| (name, json!(state))))
        .collect()
}

async fn status(_: Administrator, State(server): State<Arc<Server>>) -> Response {
    let Some(ernie) = &server.ernie else {
        return without_ernie();
    };
    Json(json!({ "success": true, "status": states(ernie).await })).into_response()
}

async fn refresh(_: Administrator, State(server): State<Arc<Server>>) -> Response {
    let Some(ernie) = &server.ernie else {
        return without_ernie();
    };
    let results = ernie.refresh().await;
    let failed: Vec<_> = results
        .iter()
        .filter(|(_, is_fresh)| !is_fresh)
        .map(|(name, _)| name.clone())
        .collect();
    let results: Map<_, _> = results
        .into_iter()
        .map(|(name, is_fresh)| (name, Value::Bool(is_fresh)))
        .collect();
    let status = states(ernie).await;
    if failed.is_empty() {
        let answer = json!({
            "success": true,
            "message": "All ERNIE caches refreshed",
            "results": results,
            "status": status,
        });
        return Json(answer).into_response();
    }
    let answer = json!({
        "success": false,
        "message": "Some ERNIE caches failed to refresh",
        "failed": failed,
        "results": results,
        "status": status,
    });
    (StatusCode::BAD_GATEWAY, Json(answer)).into_response()
}

fn updated(result: Result<Value, String>) -> Response {
    match result {
        Ok(answer) => Json(answer).into_response(),
        Err(error) => {
            tracing::error!("an update failed: {error}");
            failure(StatusCode::INTERNAL_SERVER_ERROR, error)
        }
    }
}

async fn update_organisations(_: Administrator, State(server): State<Arc<Server>>) -> Response {
    let result = server.catalogues.update_organisations().await;
    updated(result.map(|count| {
        json!({
            "message": "ROR affiliations successfully updated",
            "count": count,
            "timestamp": rfc3339(Timestamp::now()),
        })
    }))
}

async fn update_funders(_: Administrator, State(server): State<Arc<Server>>) -> Response {
    let result = server.catalogues.update_funders().await;
    updated(result.map(|count| {
        json!({
            "message": "CrossRef funders successfully updated",
            "count": count,
            "timestamp": rfc3339(Timestamp::now()),
        })
    }))
}

async fn update_timezones(_: Administrator, State(server): State<Arc<Server>>) -> Response {
    let result = server.catalogues.update_timezones().await;
    updated(result.map(|timezones| {
        json!({
            "message": "Timezones successfully updated",
            "timezones": timezones,
        })
    }))
}

async fn update_msl_vocabulary(_: Administrator, State(server): State<Arc<Server>>) -> Response {
    let result = server.catalogues.update_msl_vocabulary().await;
    updated(result.map(|version| {
        json!({
            "message": format!("Successfully updated MSL vocabularies to version {version}"),
            "version": version,
            "timestamp": ZonedDateTime::now().strftime("%Y-%m-%d %H:%M:%S").to_string(),
        })
    }))
}
