//! Requests to the server and to ORCID.

use gloo_net::http::{Request, Response};
use js_sys::encode_uri_component;
use relmo_core::dataset::{Affiliation, Dataset, License};
use relmo_core::submission::{Accepted, Event, Feedback, Reason, Refused, Start, Submission};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;

use crate::browser;

/// Why there is no answer.
#[derive(Clone, Debug, PartialEq)]
pub enum Failure {
    /// The server could not be reached, or it did not send what it should.
    Network(String),
    /// The server says no.
    Status(u16),
}

impl From<gloo_net::Error> for Failure {
    fn from(error: gloo_net::Error) -> Self {
        Self::Network(error.to_string())
    }
}

impl std::fmt::Display for Failure {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Network(message) => out.write_str(message),
            Self::Status(status) => write!(out, "HTTP {status}"),
        }
    }
}

pub type Answer<T> = Result<T, Failure>;

fn accepted(response: Response) -> Answer<Response> {
    if response.ok() {
        Ok(response)
    } else {
        Err(Failure::Status(response.status()))
    }
}

pub async fn fetch_text(address: &str) -> Answer<String> {
    Ok(accepted(Request::get(address).send().await?)?
        .text()
        .await?)
}

pub async fn fetch<T: DeserializeOwned>(address: &str) -> Answer<T> {
    Ok(accepted(Request::get(address).send().await?)?
        .json()
        .await?)
}

/// Makes a text safe as one part of an address.
fn part(text: &str) -> String {
    encode_uri_component(text).into()
}

/// Finds research organisations in ROR's list.
pub async fn organisations(query: &str, limit: usize) -> Answer<Vec<Affiliation>> {
    #[derive(Deserialize)]
    struct Organisation {
        id: String,
        name: String,
    }

    let query = part(query);
    let found: Vec<Organisation> = fetch(&format!(
        "api/v2/affiliations/search?q={query}&limit={limit}"
    ))
    .await?;
    let affiliation = |found: Organisation| Affiliation {
        ror: (found.id.rsplit('/').next()).unwrap_or_default().to_owned(),
        name: found.name,
    };
    Ok(found.into_iter().map(affiliation).collect())
}

/// The public record of a DOI, `None` if DataCite does not know it.
pub async fn doi_record(doi: &str) -> Answer<Option<Value>> {
    #[derive(Deserialize)]
    struct Found {
        found: bool,
        #[serde(default)]
        attributes: Value,
    }

    // The slash stays, because some proxies refuse an encoded one.
    let doi = part(doi).replace("%2F", "/");
    let answer: Found = fetch(&format!("api/v2/doi/lookup/{doi}")).await?;
    Ok(answer.found.then_some(answer.attributes))
}

/// Asks the registries whether a DOI is a DOI, an IGSN or a RAiD.
pub async fn registered_type(doi: &str) -> Answer<Option<String>> {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Detected {
        identifier_type: Option<String>,
    }

    let address = format!("api/v2/validation/identifier-type?doi={}", part(doi));
    let answer: Detected = fetch(&address).await?;
    Ok(answer.identifier_type)
}

/// The licenses that are allowed for a type of resource.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Licenses {
    pub allowed: Vec<License>,
    pub is_available: bool,
}

pub async fn licenses(resource_type: i64) -> Answer<Licenses> {
    #[derive(Deserialize)]
    struct Grants {
        licenses: Vec<Row>,
        availability: String,
    }
    #[derive(Deserialize)]
    struct Row {
        text: String,
        #[serde(rename = "rightsIdentifier")]
        identifier: String,
        #[serde(rename = "rightsURI")]
        uri: Option<String>,
        #[serde(rename = "schemeURI")]
        scheme_uri: Option<String>,
        #[serde(rename = "schemeName")]
        scheme: Option<String>,
    }

    let address = format!("api/v2/vocabs/licenses/resource-type/{resource_type}");
    // ERNIE's refusal comes with status 503 and the same content.
    let answer: Grants = Request::get(&address).send().await?.json().await?;
    let license = |row: Row| License {
        name: row.text,
        identifier: row.identifier,
        uri: row.uri.unwrap_or_default(),
        scheme: row.scheme.unwrap_or_default(),
        scheme_uri: row.scheme_uri.unwrap_or_default(),
    };
    Ok(Licenses {
        allowed: answer.licenses.into_iter().map(license).collect(),
        is_available: answer.availability != "unavailable",
    })
}

/* ------------------------------------------------------------------ Drafts ---- */

/// A saved form together with the search fields that still contain text.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Draft {
    pub dataset: Dataset,
    pub inputs: Vec<OpenInput>,
}

/// Text in the search field for affiliations that nobody has confirmed yet.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct OpenInput {
    pub is_author: bool,
    pub position: usize,
    pub text: String,
}

#[derive(Serialize, Deserialize)]
struct Payload {
    values: Draft,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Saved {
    pub id: String,
    pub updated_at: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    pub id: String,
    pub updated_at: String,
    /// `None` if this draft does not come from this version of RELMO.
    pub draft: Option<Draft>,
}

/// Saves a new draft, or a new state of the draft with this number. The request is on its way
/// before this returns, so the page may close directly afterwards.
pub fn save_draft(id: Option<&str>, draft: Draft) -> impl Future<Output = Answer<Saved>> + use<> {
    #[derive(Serialize)]
    struct Body {
        payload: Payload,
    }

    let body = Body {
        payload: Payload { values: draft },
    };
    let text = serde_json::to_string(&body).expect("a draft only consists of simple values");
    let answer = match id {
        Some(id) => browser::send("PUT", &format!("api/v2/drafts/{}", part(id)), &text),
        None => browser::send("POST", "api/v2/drafts", &text),
    };
    let answer = JsFuture::from(answer);
    async {
        let response = answer.await.map_err(|error| {
            let text = js_sys::Object::from(error).to_string();
            Failure::Network(text.into())
        })?;
        let response = Response::from(web_sys::Response::unchecked_from_js(response));
        Ok(accepted(response)?.json().await?)
    }
}

/// The draft with this number, or the latest one of this browser.
pub async fn find_draft(id: Option<&str>) -> Answer<Option<Found>> {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Body {
        id: String,
        updated_at: String,
        payload: Value,
    }

    let address = match id {
        Some(id) => format!("api/v2/drafts/{}", part(id)),
        None => "api/v2/drafts/session/latest".to_owned(),
    };
    let response = accepted(Request::get(&address).send().await?)?;
    if response.status() == 204 {
        return Ok(None);
    }
    let body: Body = response.json().await?;
    Ok(Some(Found {
        id: body.id,
        updated_at: body.updated_at,
        draft: serde_json::from_value::<Payload>(body.payload)
            .ok()
            .map(|payload| payload.values),
    }))
}

pub async fn delete_draft(id: &str) -> Answer<()> {
    let request = Request::delete(&format!("api/v2/drafts/{}", part(id)));
    accepted(request.send().await?).map(drop)
}

/* -------------------------------------------------- Saving and submitting ---- */

/// Asks for a token and for what the files need to contain besides the dataset.
pub async fn start() -> Answer<Start> {
    fetch("api/form/start").await
}

/// Writes to the server's log. Nobody waits for it, and it does not matter if it fails.
pub async fn log(event: Event) {
    if let Ok(request) = Request::post("api/form/event").json(&event) {
        let _ = request.send().await;
    }
}

async fn result<T: DeserializeOwned>(response: Response) -> Result<T, Refused> {
    if response.ok() {
        return response.json().await.map_err(unanswered);
    }
    let status = response.status();
    let text = response.text().await.unwrap_or_default();
    Err(serde_json::from_str(&text).unwrap_or_else(|_| unanswered(format!("HTTP {status}"))))
}

/// A refusal in the server's words, where the server did not say anything.
fn unanswered(message: impl ToString) -> Refused {
    Refused {
        reason: Reason::Request,
        message: message.to_string(),
        issues: Vec::new(),
    }
}

pub async fn submit(
    submission: &Submission,
    description: Option<&web_sys::File>,
) -> Result<Accepted, Refused> {
    let script_error = |error: JsValue| unanswered(format!("{error:?}"));
    let submission = serde_json::to_string(submission).map_err(unanswered)?;
    let parts = web_sys::FormData::new().map_err(script_error)?;
    parts
        .append_with_str("submission", &submission)
        .map_err(script_error)?;
    if let Some(file) = description {
        parts
            .append_with_blob("description", file)
            .map_err(script_error)?;
    }
    let request = Request::post("api/form/submit")
        .body(parts)
        .map_err(unanswered)?;
    result(request.send().await.map_err(unanswered)?).await
}

pub async fn send_feedback(feedback: &Feedback) -> Result<(), Refused> {
    let request = Request::post("api/form/feedback")
        .json(feedback)
        .map_err(unanswered)?;
    let response = request.send().await.map_err(unanswered)?;
    if response.ok() {
        return Ok(());
    }
    result::<Value>(response).await.map(drop)
}

/* ------------------------------------------------------------------- ORCID ---- */

const ORCID: &str = "https://pub.orcid.org/v3.0";

async fn from_orcid(address: &str) -> Answer<Value> {
    let request =
        Request::get(&format!("{ORCID}/{address}")).header("Accept", "application/vnd.orcid+json");
    Ok(accepted(request.send().await?)?.json().await?)
}

/// The public record of a person.
pub async fn orcid_record(orcid: &str) -> Answer<Value> {
    from_orcid(&format!("{orcid}/record")).await
}

/// People whose names fit to the query. ORCID refuses queries that it does not understand,
/// which means that there is nobody.
pub async fn orcid_search(query: &str) -> Answer<Value> {
    let address = format!("expanded-search/?q={}&rows=10", part(query));
    match from_orcid(&address).await {
        Err(Failure::Status(400..=499)) => Ok(Value::Null),
        answer => answer,
    }
}
