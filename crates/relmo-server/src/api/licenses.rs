//! Licenses that are allowed at the moment.

use std::sync::Arc;

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use serde_json::{Value, json};

use super::{NO_STORE, failure, vocabularies};
use crate::ernie::licenses::{Availability, Grants, License, Scope};
use crate::seeds::{self, SEEDS};
use crate::server::Server;

pub fn routes() -> Router<Arc<Server>> {
    Router::new()
        .route(
            "/vocabs/licenses/all",
            get(|State(server): State<Arc<Server>>| async move { list(&server, Scope::ALL).await }),
        )
        .route(
            "/vocabs/licenses/software",
            get(|State(server): State<Arc<Server>>| async move { list(&server, Scope::SOFTWARE).await }),
        )
        .route(
            "/vocabs/licenses/resource-type/{number}",
            get(for_resource_type),
        )
}

async fn list(server: &Server, scope: Scope) -> Response {
    let grants = server.licenses(scope).await;
    if grants.availability == Availability::Unavailable {
        return details(&grants);
    }
    let licenses: Vec<_> = grants.licenses.iter().map(row).collect();
    ([NO_STORE], Json(licenses)).into_response()
}

async fn for_resource_type(
    State(server): State<Arc<Server>>,
    Path(number): Path<String>,
) -> Response {
    let is_number = !number.starts_with('0') && number.bytes().all(|byte| byte.is_ascii_digit());
    let Some(number) = number.parse().ok().filter(|_| is_number) else {
        let answer = failure(StatusCode::BAD_REQUEST, "Select a valid resource type.");
        return ([NO_STORE], answer).into_response();
    };
    let entries = vocabularies::known_resource_types(&server)
        .await
        .unwrap_or_default();
    let entries = entries.iter().map(|entry| (entry.id, entry.name.as_str()));
    let name = seeds::name_of(&SEEDS.resource_types, entries, number);
    let Some(scope) = name.and_then(Scope::of_resource_type) else {
        let answer = failure(StatusCode::NOT_FOUND, "Unknown resource type.");
        return ([NO_STORE], answer).into_response();
    };
    details(&server.licenses(scope).await)
}

/// The licenses and how current they are.
fn details(grants: &Grants) -> Response {
    let status = match grants.availability {
        Availability::Unavailable => StatusCode::SERVICE_UNAVAILABLE,
        Availability::Available | Availability::Empty => StatusCode::OK,
    };
    let answer = json!({
        "licenses": grants.licenses.iter().map(row).collect::<Vec<_>>(),
        "availability": grants.availability,
        "source": grants.source,
        "lastUpdated": grants.last_updated,
        "profile": grants.profile,
        "scope": grants.scope,
        "error": grants.error,
    });
    (status, [NO_STORE], Json(answer)).into_response()
}

fn row(license: &License) -> Value {
    json!({
        "rights_id": license.id,
        "text": license.name,
        "rightsIdentifier": license.identifier,
        "rightsURI": license.uri,
        "schemeURI": license.scheme_uri,
        "schemeName": license.scheme_name(),
        "ernie_id": license.id,
    })
}
