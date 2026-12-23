//! Compares the API with ELMO.
//!
//! `contract/scenarios.json` contains requests, `contract/answers` what the real ELMO
//! answered to them. `tools/elmo-contract/README.md` tells how the answers were recorded.
//! Here RELMO gets the same requests, while a stand-in plays ERNIE and the other services.
//!
//! Whatever differs has to be allowed in `allow`, with the reason.

mod support;

use std::collections::HashMap;
use std::fs;

use axum::Router;
use axum::body::Body;
use axum::http::{HeaderMap, Request, header};
use http_body_util::BodyExt;
use relmo_core::config::Variant;
use relmo_server::app;
use serde::Deserialize;
use serde_json::Value;
use support::{API_KEY, Folder, Upstream, directory, read};
use tower::ServiceExt;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Scenario {
    name: String,
    #[serde(rename = "about")]
    _about: String,
    #[serde(default)]
    variant: Variant,
    #[serde(default)]
    ernie: Option<bool>,
    #[serde(default)]
    upstream: Option<String>,
    /// Whether ELMO was installed with its list of free keywords.
    #[serde(default)]
    keywords: bool,
    steps: Vec<Step>,
}

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct Step {
    /// Changes how the other services behave.
    upstream: Option<String>,
    /// Makes everything in the cache this many seconds older.
    age: Option<i64>,
    /// Below `/api/v2`.
    path: Option<String>,
    /// The complete path.
    address: Option<String>,
    method: Option<String>,
    key: Option<String>,
    session: Option<String>,
    json: Option<Value>,
    text: Option<String>,
    /// Remembers the number of a draft under this name.
    capture: Option<String>,
}

#[derive(Debug, Deserialize)]
struct Answer {
    request: String,
    status: u16,
    headers: HashMap<String, String>,
    body: Value,
}

/// RELMO with what ELMO had while its answers were recorded.
fn start(folder: &Folder, scenario: &Scenario, upstream: &Upstream) -> Router {
    let copy = |from: &str, to: &str| {
        fs::copy(directory().join(from), folder.0.join(to)).unwrap();
    };
    copy("affiliations.json", "storage/cache/affiliations.json");
    if scenario.keywords {
        copy("keywords.json", "storage/keywords.json");
    }
    let mut settings = folder.settings(upstream);
    settings.variant = scenario.variant;
    if scenario.ernie == Some(false) {
        settings.ernie = None;
    }
    app(settings).unwrap()
}

/// Changes the cache like the script that recorded the answers. RELMO reads files again
/// that have changed.
fn age(folder: &Folder, seconds: i64) {
    for entry in fs::read_dir(folder.0.join("storage/cache")).unwrap() {
        let path = entry.unwrap().path();
        let content = path.is_file().then(|| fs::read(&path).unwrap());
        let Some(mut content) =
            content.and_then(|content| serde_json::from_slice::<Value>(&content).ok())
        else {
            continue;
        };
        let Some(updated) = content["lastUpdated"].as_str() else {
            continue;
        };
        let updated: jiff::Timestamp = updated.parse().unwrap();
        let updated = updated - jiff::SignedDuration::from_secs(seconds);
        let updated = updated.strftime("%Y-%m-%dT%H:%M:%S+00:00").to_string();
        content["lastUpdated"] = updated.into();
        if let Some(fetched) = content["fetchedAt"].as_f64() {
            content["fetchedAt"] = (fetched - seconds as f64).into();
        }
        fs::write(&path, content.to_string()).unwrap();
    }
}

async fn compare(name: &str) {
    let scenarios: Vec<Scenario> = read("scenarios.json");
    let scenario = scenarios
        .into_iter()
        .find(|scenario| scenario.name == name)
        .unwrap();
    let mut expected = read::<Vec<Answer>>(&format!("answers/{name}.json")).into_iter();
    let upstream = Upstream::start().await;
    if let Some(state) = &scenario.upstream {
        upstream.change(state);
    }
    let folder = Folder::new();
    let relmo = start(&folder, &scenario, &upstream);
    let mut cookies: HashMap<String, String> = HashMap::new();
    let mut captured: HashMap<String, String> = HashMap::new();
    let mut differences = Vec::new();

    for step in scenario.steps {
        if let Some(state) = &step.upstream {
            upstream.change(state);
            continue;
        }
        if let Some(seconds) = step.age {
            age(&folder, seconds);
            continue;
        }
        let mut address = step.address.unwrap_or_else(|| {
            let path = step.path.as_deref().expect("a step has a path");
            format!("/api/v2{path}")
        });
        for (name, id) in &captured {
            address = address.replace(&format!("{{{name}}}"), id);
        }
        let mut request = Request::builder()
            .method(step.method.as_deref().unwrap_or("GET"))
            .uri(address);
        if let Some(key) = &step.key {
            let is_right = key == "right";
            let key = if is_right { API_KEY } else { "x" };
            request = request.header("X-API-KEY", key);
        }
        let session = step.session.unwrap_or_default();
        if let Some(cookie) = cookies.get(&session) {
            request = request.header(header::COOKIE, cookie);
        }
        let body = match (step.json, step.text) {
            (Some(json), _) => json.to_string(),
            (None, text) => text.unwrap_or_default(),
        };
        let request = request.body(Body::from(body)).unwrap();
        let response = relmo.clone().oneshot(request).await.unwrap();

        let (parts, body) = response.into_parts();
        if let Some(cookie) = parts.headers.get(header::SET_COOKIE) {
            let cookie = cookie.to_str().unwrap().split(';').next().unwrap();
            cookies.insert(session, cookie.to_owned());
        }
        let body = body.collect().await.unwrap().to_bytes();
        let body = if body.is_empty() {
            Value::Null
        } else {
            serde_json::from_slice(&body)
                .unwrap_or_else(|_| String::from_utf8_lossy(&body).into_owned().into())
        };
        if let Some(name) = step.capture {
            captured.insert(name, body["id"].as_str().unwrap().to_owned());
        }

        let elmo = expected.next().expect("there is an answer for every step");
        let mut complain = |message: String| {
            differences.push(format!("{}: {message}", elmo.request));
        };
        if parts.status.as_u16() != elmo.status {
            complain(format!(
                "status {} instead of {}",
                parts.status, elmo.status
            ));
        }
        compare_headers(&elmo, &parts.headers, &mut complain);
        compare_values(&elmo.request, "", &elmo.body, &body, &mut complain);
    }
    assert!(
        expected.next().is_none(),
        "there are more answers than steps"
    );
    assert!(
        differences.is_empty(),
        "{} differences:\n{}",
        differences.len(),
        differences.join("\n")
    );
}

fn compare_headers(elmo: &Answer, relmo: &HeaderMap, complain: &mut impl FnMut(String)) {
    let relmo = |name: &str| {
        let value = relmo.get(name).and_then(|value| value.to_str().ok());
        value.unwrap_or_default().to_owned()
    };
    // ELMO often sends JSON as "text/html", because that is the default of PHP.
    if !elmo.body.is_null() {
        let content_type = relmo("content-type");
        let is_json = content_type.split(';').next() == Some("application/json");
        if !is_json {
            complain(format!("content type \"{content_type}\""));
        }
    }
    let elmo = |name: &str| elmo.headers.get(name).cloned().unwrap_or_default();
    if elmo("cache-control").contains("no-store") && !relmo("cache-control").contains("no-store") {
        complain("may be stored".to_owned());
    }
    if elmo("content-disposition") != relmo("content-disposition") {
        complain("another file name".to_owned());
    }
}

/// `place` is the way through the JSON, for example `/relations/0/id`.
fn compare_values(
    request: &str,
    place: &str,
    elmo: &Value,
    relmo: &Value,
    complain: &mut impl FnMut(String),
) {
    if allow(request, place, elmo, relmo) {
        return;
    }
    match (elmo, relmo) {
        (Value::Object(one), Value::Object(two)) => {
            for name in one
                .keys()
                .chain(two.keys().filter(|name| !one.contains_key(*name)))
            {
                let place = format!("{place}/{name}");
                match (one.get(name), two.get(name)) {
                    (Some(one), Some(two)) => {
                        compare_values(request, &place, one, two, complain);
                    }
                    (Some(_), None) => complain(format!("{place} is missing")),
                    (None, _) if is_addition(request, name) => {}
                    (None, _) => complain(format!("{place} is new")),
                }
            }
        }
        (Value::Array(one), Value::Array(two)) if one.len() == two.len() => {
            for (index, (one, two)) in one.iter().zip(two).enumerate() {
                compare_values(request, &format!("{place}/{index}"), one, two, complain);
            }
        }
        _ if elmo == relmo => {}
        _ => complain(format!("{place} is {relmo} instead of {elmo}")),
    }
}

/// The differences that are intended. `docs/deviations-from-elmo.md` explains them.
fn allow(request: &str, place: &str, elmo: &Value, relmo: &Value) -> bool {
    let name = place.rsplit('/').next().unwrap_or_default();
    let is_draft = request.contains("/drafts");
    match name {
        // Moments differ, but not in their form.
        "updatedAt" | "lastUpdated" | "timestamp" => {
            let digits = |value: &Value| {
                value
                    .as_str()
                    .map(|text| text.replace(|character: char| character.is_ascii_digit(), "0"))
            };
            digits(elmo) == digits(relmo)
        }
        "age" => elmo.is_u64() && relmo.is_u64(),
        "ageFormatted" => {
            let is_age = |value: &Value| value.is_null() || value.is_string();
            is_age(elmo) && is_age(relmo)
        }
        "id" | "checksum" if is_draft => {
            let length = |value: &Value| value.as_str().map(str::len);
            length(elmo) == length(relmo)
        }
        "rights_id" => elmo.is_i64() && relmo.is_i64(),
        // ELMO takes the number from its database. A new entry gets the next free number,
        // and null as long as ERNIE was never there.
        "id" => {
            let is_new = match elmo.as_i64() {
                Some(id) => !is_seed(request, id),
                None => elmo.is_null(),
            };
            is_new && relmo.is_i64()
        }
        // RELMO remembers the last error, ELMO forgets it after each request.
        "error" if request.contains("/licenses/") || place.contains("/licenses:") => {
            relmo.is_string() && (elmo.is_string() || place.contains("/licenses:"))
        }
        // RELMO knows what the types mean, even if ERNIE does not say so.
        "description" if request == "GET /vocabs/resourcetypes" => {
            elmo == "" && relmo.as_str().is_some_and(|text| !text.is_empty())
        }
        // The reasons why a download failed come from different libraries.
        "error" if request == "GET /update/crossref" => relmo
            .as_str()
            .is_some_and(|error| error.starts_with("Failed to fetch CrossRef API: ")),
        // ELMO rounds the distance to UTC in the wrong direction west of Greenwich.
        "label" if elmo == "UTC-04:30 (America/St_Johns)" => {
            relmo == "UTC-03:30 (America/St_Johns)"
        }
        // ELMO prefers the beginning of a list, RELMO the best hit.
        "0" if ["0", "abc"].iter().any(|limit| {
            request == format!("GET /affiliations/search?q=potsdam&limit={limit}")
        }) =>
        {
            relmo["name"] == "Potsdam"
        }
        // ELMO writes a warning of PHP in front of the JSON.
        "" => elmo
            .as_str()
            .and_then(|text| text.split_once('{'))
            .is_some_and(|(_, json)| relmo.to_string().strip_prefix('{') == Some(json)),
        _ => false,
    }
}

/// What RELMO says in addition. `docs/deviations-from-elmo.md` explains this, too.
fn is_addition(request: &str, name: &str) -> bool {
    request.starts_with("GET /doi/lookup/")
        && ["publisher", "alternateIdentifiers", "relatedItems"].contains(&name)
}

/// Whether ELMO's installation gave an entry this number.
fn is_seed(request: &str, id: i64) -> bool {
    let list = match request {
        "GET /vocabs/relations" => "relations",
        "GET /vocabs/resourcetypes" => "resourceTypes",
        "GET /vocabs/titletypes" => "titleTypes",
        "GET /vocabs/languages" => "languages",
        _ => return true,
    };
    let seeds: Value = serde_json::from_str(include_str!("../src/seeds.json")).unwrap();
    let mut seeds = seeds[list].as_array().unwrap().iter();
    seeds.any(|seed| seed["id"] == id)
}

macro_rules! scenarios {
    ($($function:ident: $name:literal,)*) => {
        $(#[tokio::test]
        async fn $function() {
            compare($name).await;
        })*

        #[test]
        fn every_scenario_has_a_test() {
            let scenarios: Vec<Scenario> = read("scenarios.json");
            let names: Vec<_> = scenarios.iter().map(|scenario| scenario.name.as_str()).collect();
            assert_eq!(names, [$($name),*]);
        }
    };
}

scenarios! {
    ernie: "ernie",
    msl: "msl",
    without_ernie: "without-ernie",
    ernie_down: "ernie-down",
    ernie_lost: "ernie-lost",
    licenses_revoked: "licenses-revoked",
    lookups: "lookups",
    updates: "updates",
    keywords: "keywords",
    export: "export",
    drafts: "drafts",
}

/// ELMO knows nothing about this list of ERNIE. It always asks ROR, see `updates`.
#[tokio::test]
async fn organisations_come_from_ernie_if_it_has_them() {
    let upstream = Upstream::start().await;
    upstream.change("withOrganisations");
    let folder = Folder::new();
    let app = app(folder.settings(&upstream)).unwrap();
    let get = async |path: &str| -> Value {
        let request = Request::get(path).header("X-API-Key", API_KEY);
        let request = request.body(Body::empty()).unwrap();
        let response = app.clone().oneshot(request).await.unwrap();
        let body = response.into_body().collect().await.unwrap().to_bytes();
        serde_json::from_slice(&body).unwrap()
    };
    assert_eq!(get("/api/v2/update/ror").await["count"], 1);
    let found = get("/api/v2/affiliations/search?q=ike").await;
    assert_eq!(found[0]["id"], "https://ror.org/000000005");
}
