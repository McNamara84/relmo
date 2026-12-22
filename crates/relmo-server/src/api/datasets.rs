//! Files of submitted datasets.
//!
//! ELMO gives them to everybody who knows a number. They contain email addresses, so
//! RELMO asks for the API key, and it forgets a submission after 30 days.

use std::sync::Arc;

use axum::Router;
use axum::extract::{Path, State};
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use relmo_core::export;

use super::{Administrator, failure};
use crate::server::Server;
use crate::submissions::Stored;

const XML: &str = "application/xml; charset=utf-8";

pub fn routes() -> Router<Arc<Server>> {
    Router::new()
        .route("/dataset/export/{id}/all", get(envelope))
        .route("/dataset/export/{id}/all/download", get(envelope_download))
        .route("/dataset/export/{id}/{scheme}", get(file))
        .route("/dataset/export/{id}/{scheme}/download", get(file_download))
        .route("/dataset/icgem_export/{id}", get(icgem))
}

/// The text of ELMO, which scripts may look for.
const UNKNOWN: &str = "Resource nicht gefunden!";

fn find(server: &Server, id: &str) -> Result<Stored, Response> {
    let id = id.parse().ok();
    id.and_then(|id| server.submissions.get(id))
        .ok_or_else(|| failure(StatusCode::BAD_REQUEST, UNKNOWN))
}

fn attachment(name: &str) -> [(header::HeaderName, String); 1] {
    let value = format!("attachment; filename=\"{name}\"");
    [(header::CONTENT_DISPOSITION, value)]
}

async fn envelope(
    _: Administrator,
    State(server): State<Arc<Server>>,
    Path(id): Path<String>,
) -> Result<Response, Response> {
    let submission = find(&server, &id)?;
    let context = server.context(&submission.day).await;
    let file = export::envelope(&submission.dataset, &context);
    Ok(([(header::CONTENT_TYPE, XML)], file).into_response())
}

async fn envelope_download(
    key: Administrator,
    state: State<Arc<Server>>,
    Path(id): Path<String>,
) -> Result<Response, Response> {
    let answer = envelope(key, state, Path(id.clone())).await?;
    let content_type = [(header::CONTENT_TYPE, "application/octet-stream")];
    let name = attachment(&format!("dataset_{id}_all.xml"));
    Ok((content_type, name, answer).into_response())
}

async fn file(
    _: Administrator,
    State(server): State<Arc<Server>>,
    Path((id, scheme)): Path<(String, String)>,
) -> Result<Response, Response> {
    type Writer = fn(&relmo_core::dataset::Dataset, &export::Context) -> String;
    let (content_type, write): (_, Writer) = match scheme.to_ascii_lowercase().as_str() {
        "datacite" => (XML, export::datacite),
        "iso" => (XML, export::iso),
        "jsonld" => ("application/ld+json; charset=utf-8", export::jsonld),
        _ => {
            return Err(failure(
                StatusCode::BAD_REQUEST,
                "Invalid metadata scheme. Supported schemes are: datacite, iso, jsonld",
            ));
        }
    };
    let submission = find(&server, &id)?;
    let context = server.context(&submission.day).await;
    let content = write(&submission.dataset, &context);
    Ok(([(header::CONTENT_TYPE, content_type)], content).into_response())
}

async fn file_download(
    key: Administrator,
    state: State<Arc<Server>>,
    Path((id, scheme)): Path<(String, String)>,
) -> Result<Response, Response> {
    let scheme = scheme.to_ascii_lowercase();
    let answer = file(key, state, Path((id.clone(), scheme.clone()))).await?;
    let ending = if scheme == "jsonld" { "jsonld" } else { "xml" };
    let name = attachment(&format!("dataset_{id}_{scheme}.{ending}"));
    Ok((name, answer).into_response())
}

/// Only for models of the gravity field.
async fn icgem(
    _: Administrator,
    State(server): State<Arc<Server>>,
    Path(id): Path<String>,
) -> Result<Response, Response> {
    let submission = find(&server, &id).ok();
    let submission = submission.filter(|submission| submission.dataset.gravity.is_some());
    let submission = submission.ok_or_else(|| failure(StatusCode::NOT_FOUND, UNKNOWN))?;
    let context = server.context(&submission.day).await;
    let file = export::icgem(&submission.dataset, &context);
    Ok(([(header::CONTENT_TYPE, XML)], file).into_response())
}
