//! What only the form of RELMO itself uses: submitting, feedback and the log of visits.

use std::sync::Arc;

use axum::extract::{DefaultBodyLimit, Multipart, State};
use axum::http::{StatusCode, header};
use axum::middleware::from_fn_with_state;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use jiff::ZonedDateTime;
use lettre::Address;
use lettre::message::Mailbox;
use relmo_core::config::Variant;
use relmo_core::dataset::{Dataset, Party, Reachability};
use relmo_core::export;
use relmo_core::submission::{
    Accepted, Event, Feedback, LARGEST_DESCRIPTION, Reason, Refused, Start, Submission,
};
use relmo_core::validation::{self, Issue, Rules};
use relmo_core::vocabulary::TitleType;
use unicode_normalization::UnicodeNormalization;

use crate::base_path::BasePath;
use crate::doi::LookupError;
use crate::ernie::licenses::{Availability, Scope};
use crate::gravity;
use crate::mail::{File, Mail, texts};
use crate::server::Server;
use crate::session::{Action, Refusal, SessionId, remember_browser};
use crate::storage;
use crate::submissions::{Description, Stored};

/// Room for the description and a very long dataset.
const LARGEST_SUBMISSION: usize = LARGEST_DESCRIPTION + 10 * 1024 * 1024;
const LARGEST_FEEDBACK: usize = 200 * 1024;
const LARGEST_EVENT: usize = 4 * 1024;

pub fn routes(base_path: &Option<BasePath>) -> Router<Arc<Server>> {
    Router::new()
        .route("/api/form/start", get(start))
        .route(
            "/api/form/submit",
            post(submit).layer(DefaultBodyLimit::max(LARGEST_SUBMISSION)),
        )
        .route(
            "/api/form/feedback",
            post(feedback).layer(DefaultBodyLimit::max(LARGEST_FEEDBACK)),
        )
        .route(
            "/api/form/event",
            post(event).layer(DefaultBodyLimit::max(LARGEST_EVENT)),
        )
        .layer(from_fn_with_state(base_path.clone(), remember_browser))
}

async fn start(State(server): State<Arc<Server>>, visitor: SessionId) -> impl IntoResponse {
    let start = Start {
        token: server.visitors.token(&visitor),
        export: server.context(&today(&ZonedDateTime::now())).await,
    };
    ([(header::CACHE_CONTROL, "no-store")], Json(start))
}

/// An answer that explains why nothing happened.
struct No(StatusCode, Refused);

impl No {
    fn new(status: StatusCode, reason: Reason, message: impl Into<String>) -> Self {
        let refused = Refused {
            reason,
            message: message.into(),
            issues: Vec::new(),
        };
        Self(status, refused)
    }

    fn unprocessable(reason: Reason, message: impl Into<String>) -> Self {
        Self::new(StatusCode::UNPROCESSABLE_ENTITY, reason, message)
    }

    fn request(message: impl Into<String>) -> Self {
        Self::new(StatusCode::BAD_REQUEST, Reason::Request, message)
    }

    fn issues(issues: Vec<Issue>) -> Self {
        let mut no = Self::unprocessable(Reason::Dataset, "Fields are missing or wrong.");
        no.1.issues = issues;
        no
    }
}

impl IntoResponse for No {
    fn into_response(self) -> Response {
        (self.0, Json(self.1)).into_response()
    }
}

impl From<Refusal> for No {
    /// The texts are those of ELMO.
    fn from(refusal: Refusal) -> Self {
        match refusal {
            Refusal::Honeypot => Self::request("Invalid request."),
            Refusal::Token => Self::new(
                StatusCode::FORBIDDEN,
                Reason::Token,
                "Invalid request. Please reload the page and try again.",
            ),
            Refusal::TooMany => Self::new(
                StatusCode::TOO_MANY_REQUESTS,
                Reason::TooManyRequests,
                "Too many requests. Please try again later.",
            ),
            Refusal::TooFast => Self::new(
                StatusCode::BAD_REQUEST,
                Reason::TooFast,
                "Form filled out too quickly. Please take more time.",
            ),
        }
    }
}

async fn submit(
    State(server): State<Arc<Server>>,
    visitor: SessionId,
    parts: Multipart,
) -> Result<Json<Accepted>, No> {
    let (submission, description) = read_parts(parts).await?;
    let proof = &submission.proof;
    server
        .visitors
        .allow(&visitor, Action::Submit, &proof.token, &proof.trap)?;

    let mut dataset = submission.dataset.normalized();
    let is_gem = server.variant == Variant::Gem;
    if is_gem {
        // What is missing then shows up as a mistake.
        dataset.gravity.get_or_insert_default();
    } else {
        dataset.gravity = None;
    }
    let rules = Rules {
        own_doi: !is_gem,
        institutions_as_contact: server.institutions_as_contact,
        ..Rules::default()
    };
    let issues = validation::issues(&dataset, rules);
    if !issues.is_empty() {
        return Err(No::issues(issues));
    }
    let is_published = check_doi(&server, &mut dataset).await?;
    check_license(&server, &mut dataset).await?;
    let data_url = check_data_url(&submission.data_url)?;
    let description = description.map(recognise).transpose()?;

    let now = ZonedDateTime::now();
    let submission = Stored {
        id: 0,
        submitted_at: now.strftime("%Y-%m-%dT%H:%M:%S%:z").to_string(),
        day: today(&now),
        weeks: submission.weeks.filter(|weeks| [2, 4, 6].contains(weeks)),
        data_url,
        dataset,
    };
    let submission = server
        .submissions
        .add(submission, description.as_ref())
        .map_err(|error| {
            tracing::error!("cannot save a submission: {error}");
            No::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                Reason::NotSaved,
                "The server could not save your submission.",
            )
        })?;
    server.keywords.add(&submission.dataset.free_keywords);

    let contacts = contacts(&submission.dataset);
    let mails = mails(
        &server,
        &submission,
        description,
        &contacts,
        is_published,
        &now,
    )
    .await;
    for mail in mails {
        if let Err(error) = server.mailer.send(mail).await {
            let id = submission.id;
            tracing::error!(
                "ACTION REQUIRED: the curators do not know about submission {id}: {error}"
            );
            let contact = curators(&server);
            let message = format!(
                "The server could not send an email about your submission. Your data has been saved with the number {id}. Please contact {contact} and name this number."
            );
            let reason = Reason::MailFailed {
                id: Some(id),
                contact,
            };
            return Err(No::new(StatusCode::BAD_GATEWAY, reason, message));
        }
    }
    tracing::info!(id = submission.id, "sent a submission to the curators");

    Ok(Json(Accepted {
        id: submission.id,
        simulated: server.mailer.is_simulated(),
        unconfirmed: confirm(&server, &submission.dataset, contacts).await,
    }))
}

/// The dataset as JSON and, if there is one, the file with the description.
async fn read_parts(mut parts: Multipart) -> Result<(Submission, Option<Vec<u8>>), No> {
    let broken = |error: axum::extract::multipart::MultipartError| {
        No::new(error.status(), Reason::Request, error.body_text())
    };
    let mut submission = None;
    let mut description = None;
    while let Some(part) = parts.next_field().await.map_err(broken)? {
        let name = part.name().unwrap_or_default().to_owned();
        let content = part.bytes().await.map_err(broken)?;
        match name.as_str() {
            "submission" => {
                let content = serde_json::from_slice(&content)
                    .map_err(|error| No::request(format!("Invalid submission: {error}")))?;
                submission = Some(content);
            }
            "description" if !content.is_empty() => description = Some(content.to_vec()),
            _ => {}
        }
    }
    let submission = submission.ok_or_else(|| No::request("There is no submission."))?;
    Ok((submission, description))
}

/// Somebody who names a DOI wants a new version of a published dataset. Tells whether
/// that is the case and fills in the version.
async fn check_doi(server: &Server, dataset: &mut Dataset) -> Result<bool, No> {
    // A model of the gravity field may have a DOI from anywhere.
    if dataset.doi.is_empty() || server.variant == Variant::Gem {
        return Ok(false);
    }
    let contact = curators(server);
    let refuse = |reason, message: &str| {
        No::unprocessable(reason, format!("{message} Please contact {contact}."))
    };
    let unchecked = "The DOI could not be verified with DataCite.";
    let published = match server.registry.lookup(&dataset.doi).await {
        Ok(Some(published)) => published,
        Ok(None) => {
            return Err(refuse(
                Reason::UnknownDoi,
                "The DOI was not found in public DataCite records.",
            ));
        }
        Err(LookupError::InvalidDoi | LookupError::Upstream(_)) => {
            return Err(refuse(Reason::UncheckedDoi, unchecked));
        }
    };
    let text = |name: &str| {
        let value = published.get(name).and_then(|value| value.as_str());
        value.unwrap_or_default().trim()
    };
    if !text("doi").is_empty() && !text("doi").eq_ignore_ascii_case(&dataset.doi) {
        return Err(refuse(Reason::UncheckedDoi, unchecked));
    }
    let expected = validation::next_version(text("version")).ok_or_else(|| {
        refuse(
            Reason::UnclearVersion,
            "The published DOI has an unclear version.",
        )
    })?;
    if !dataset.version.is_empty() && dataset.version != expected {
        let message = format!(
            "The version for this existing DOI must be {expected}. Please review the suggested major version."
        );
        return Err(No::unprocessable(
            Reason::WrongVersion { expected },
            message,
        ));
    }
    dataset.version = expected;
    Ok(true)
}

/// Compares with what ERNIE allows right now and takes over the data of ERNIE.
async fn check_license(server: &Server, dataset: &mut Dataset) -> Result<(), No> {
    let scope = dataset
        .resource_type
        .and_then(|resource_type| Scope::of_resource_type(resource_type.as_str()));
    let not_allowed = || {
        No::unprocessable(
            Reason::LicenseNotAllowed,
            "This license is not currently allowed for this Resource Type. Please choose an allowed license.",
        )
    };
    let (Some(scope), Some(chosen)) = (scope, &dataset.license) else {
        return Err(not_allowed());
    };
    let grants = server.licenses(scope).await;
    if grants.availability == Availability::Unavailable {
        return Err(No::new(
            StatusCode::SERVICE_UNAVAILABLE,
            Reason::LicensesUnavailable,
            "Allowed licenses are currently unavailable. Please try again later.",
        ));
    }
    let mut allowed: Vec<_> = (grants.licenses.into_iter())
        .map(relmo_core::dataset::License::from)
        .collect();
    let index = chosen.find_in(&allowed).ok_or_else(not_allowed)?;
    dataset.license = Some(allowed.swap_remove(index));
    Ok(())
}

/// Accepts web and FTP addresses, also without `https://`.
fn check_data_url(typed: &str) -> Result<String, No> {
    let typed = typed.trim();
    if typed.is_empty() {
        return Ok(String::new());
    }
    let address = if typed.contains("://") {
        typed.to_owned()
    } else {
        format!("https://{typed}")
    };
    reqwest::Url::parse(&address)
        .ok()
        .filter(|url| ["http", "https", "ftp", "ftps"].contains(&url.scheme()) && url.has_host())
        .map(String::from)
        .ok_or_else(|| No::unprocessable(Reason::DataUrl, "Invalid data URL provided"))
}

/// Looks at the content, because anybody can choose a name.
fn recognise(content: Vec<u8>) -> Result<Description, No> {
    if content.is_empty() {
        return Err(No::unprocessable(
            Reason::DescriptionEmpty,
            "The file is empty.",
        ));
    }
    if content.len() > LARGEST_DESCRIPTION {
        return Err(No::unprocessable(
            Reason::DescriptionSize,
            "File size exceeds maximum limit of 10MB.",
        ));
    }
    let is_docx = || {
        zip::ZipArchive::new(std::io::Cursor::new(&content))
            .is_ok_and(|archive| archive.index_for_name("word/document.xml").is_some())
    };
    let (extension, content_type) = if content.starts_with(b"%PDF-") {
        ("pdf", "application/pdf")
    } else if content.starts_with(b"\xD0\xCF\x11\xE0\xA1\xB1\x1A\xE1") {
        ("doc", "application/msword")
    } else if is_docx() {
        (
            "docx",
            "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        )
    } else {
        return Err(No::unprocessable(
            Reason::DescriptionType,
            "Invalid file type. Only PDF, DOC, and DOCX files are allowed.",
        ));
    };
    Ok(Description {
        extension,
        content_type,
        content,
    })
}

/// Who can help if the server cannot.
fn curators(server: &Server) -> String {
    if server.variant == Variant::Gem {
        return server.icgem.address.to_string();
    }
    let address = server.submission_address.as_ref();
    address.map_or_else(|| server.repository_email.clone(), Address::to_string)
}

struct Contact {
    name: String,
    is_person: bool,
    email: String,
}

impl Contact {
    fn mailbox(&self) -> Option<Mailbox> {
        let address = self.email.parse().ok()?;
        Some(Mailbox::new(Some(self.name.clone()), address))
    }
}

/// Everybody who is named as a contact, each address once.
fn contacts(dataset: &Dataset) -> Vec<Contact> {
    let authors = dataset
        .authors
        .iter()
        .filter(|author| author.is_contact)
        .map(|author| (&author.party, &author.reachability));
    let contributors = dataset
        .contributors
        .iter()
        .filter(|contributor| contributor.is_contact())
        .map(|contributor| (&contributor.party, &contributor.reachability));
    let mut contacts: Vec<Contact> = Vec::new();
    for (party, Reachability { email, .. }) in authors.chain(contributors) {
        let is_known = |known: &Contact| known.email.eq_ignore_ascii_case(email);
        if email.is_empty() || contacts.iter().any(is_known) {
            continue;
        }
        contacts.push(Contact {
            name: spoken_name(party),
            is_person: party.person().is_some(),
            email: email.clone(),
        });
    }
    contacts
}

/// First name first, unlike in the files.
fn spoken_name(party: &Party) -> String {
    match party {
        Party::Person(person) => format!("{} {}", person.first_name, person.last_name)
            .trim()
            .to_owned(),
        Party::Institution(institution) => institution.name.clone(),
    }
}

fn main_title(dataset: &Dataset) -> &str {
    let mut titles = dataset.titles.iter();
    titles
        .find(|title| title.kind == TitleType::MainTitle)
        .map_or("", |title| &title.text)
}

/// The main title as catalogues show it.
fn public_title(dataset: &Dataset) -> String {
    let title = main_title(dataset);
    let model = dataset.gravity.as_ref();
    model.map_or_else(|| title.to_owned(), |model| model.title(title))
}

/// The curators of GFZ get every dataset, but only those models that need a DOI. ICGEM
/// gets all models in its own format. The description goes to whoever is first.
async fn mails(
    server: &Server,
    submission: &Stored,
    description: Option<Description>,
    contacts: &[Contact],
    is_published: bool,
    now: &ZonedDateTime,
) -> Vec<Mail> {
    let Stored { id, dataset, .. } = submission;
    let is_gem = dataset.gravity.is_some();
    let has_doi = !dataset.doi.is_empty();
    let submitted_at = german_time(now);
    let title = public_title(dataset);
    let first_author = (dataset.authors.first()).map(|author| spoken_name(&author.party));
    let contact = contacts.first();
    let summary = texts::Summary {
        id: *id,
        weeks: submission.weeks,
        data_url: &submission.data_url,
        title: &title,
        first_author: first_author.as_deref().unwrap_or_default(),
        contact: contact.map_or("", |contact| &contact.name),
        contacts: contacts.iter().map(|it| it.email.as_str()).collect(),
        submitted_at: &submitted_at,
        has_data_description: description.is_some(),
        published_doi: is_published.then_some(dataset.doi.as_str()),
    };
    let dataset = if is_gem {
        gravity::curated(dataset.clone())
    } else {
        dataset.clone()
    };
    let name = file_name(*id, &dataset, now);
    let context = server.context(&submission.day).await;
    let mut description = description.map(|description| File {
        name: format!("data-description.{}", description.extension),
        content_type: description.content_type,
        content: description.content,
    });
    let mut mails = Vec::new();

    if !(is_gem && has_doi) {
        let icgem = server.icgem.address.to_string();
        let text = texts::for_curators(&summary, is_gem.then_some(&icgem));
        let context = export::Context {
            submitted: Some(submission.day.clone()),
            ..context.clone()
        };
        let content = export::envelope(&dataset, &context);
        mails.push(Mail {
            to: server.submission_address.clone().map(Mailbox::from),
            from: "RELMO XML Submission System",
            reply_to: contact.and_then(Contact::mailbox),
            subject: text.subject,
            text: text.text,
            html: Some(text.html),
            files: std::iter::once(metadata(name.clone(), content))
                .chain(description.take())
                .collect(),
        });
    }
    if is_gem {
        let text = texts::for_icgem(
            &summary,
            &texts::Model {
                doi: has_doi.then_some(dataset.doi.as_str()),
                upload_url: &server.icgem.upload_url,
            },
        );
        let content = export::icgem(&dataset, &context);
        mails.push(Mail {
            to: Some(server.icgem.address.clone().into()),
            from: "RELMO-GEM Submission System",
            reply_to: None,
            subject: text.subject,
            text: text.text,
            html: Some(text.html),
            files: std::iter::once(metadata(name, content))
                .chain(description)
                .collect(),
        });
    }
    mails
}

fn metadata(name: String, content: String) -> File {
    File {
        name,
        content_type: "application/xml",
        content: content.into_bytes(),
    }
}

/// Thanks the contacts and returns those who could not be reached.
async fn confirm(server: &Server, dataset: &Dataset, contacts: Vec<Contact>) -> Vec<String> {
    let mut unconfirmed = Vec::new();
    if server.variant == Variant::Gem && !server.icgem.confirms_submissions {
        return unconfirmed;
    }
    let title = public_title(dataset);
    for Contact {
        name,
        is_person,
        email,
    } in contacts
    {
        // An institution cannot be addressed with "Dear".
        let name = if is_person { name } else { String::new() };
        let texts::Text {
            subject,
            text,
            html,
        } = texts::for_contact(&name, &title);
        let sent = match email.parse() {
            Ok(address) => {
                let name = Some(name).filter(|name| !name.is_empty());
                let mail = Mail {
                    to: Some(Mailbox::new(name, address)),
                    from: "RELMO System",
                    reply_to: None,
                    subject,
                    text,
                    html: Some(html),
                    files: Vec::new(),
                };
                server.mailer.send(mail).await
            }
            Err(error) => Err(format!("{error}")),
        };
        if let Err(error) = sent {
            tracing::warn!("a contact did not get a confirmation: {error}");
            unconfirmed.push(email);
        }
    }
    unconfirmed
}

/// For example `metadata12-Mueller-Seismic_data-2026-12-22_10-00-00.xml`.
fn file_name(id: u64, dataset: &Dataset, now: &ZonedDateTime) -> String {
    let author = dataset.authors.iter().find_map(|author| {
        let person = author.party.person()?;
        Some(person.last_name.as_str())
    });
    let title: String = main_title(dataset).chars().take(30).collect();
    format!(
        "metadata{id}-{}-{}-{}.xml",
        plain(author.unwrap_or_default(), "unknown"),
        plain(&title, "untitled"),
        now.strftime("%Y-%m-%d_%H-%M-%S")
    )
}

/// Only characters that every system allows in the name of a file.
fn plain(text: &str, without: &str) -> String {
    let mut plain = String::new();
    // Composed first, because an "ä" can also be an "a" with two dots behind it.
    for character in text.nfc() {
        match character {
            'ä' => plain.push_str("ae"),
            'ö' => plain.push_str("oe"),
            'ü' => plain.push_str("ue"),
            'Ä' => plain.push_str("Ae"),
            'Ö' => plain.push_str("Oe"),
            'Ü' => plain.push_str("Ue"),
            'ß' => plain.push_str("ss"),
            _ => {
                // The first character of the decomposition is the letter without accents.
                let letter = std::iter::once(character).nfd().next().unwrap_or('_');
                if letter.is_ascii_alphanumeric() || "._-".contains(letter) {
                    plain.push(letter);
                } else if !plain.ends_with('_') {
                    plain.push('_');
                }
            }
        }
    }
    match plain.trim_matches('_') {
        "" => without.to_owned(),
        plain => plain.to_owned(),
    }
}

fn today(now: &ZonedDateTime) -> String {
    now.strftime("%Y-%m-%d").to_string()
}

fn german_time(now: &ZonedDateTime) -> String {
    now.strftime("%d.%m.%Y %H:%M:%S").to_string()
}

async fn feedback(
    State(server): State<Arc<Server>>,
    visitor: SessionId,
    Json(feedback): Json<Feedback>,
) -> Result<StatusCode, No> {
    let Feedback { proof, answers } = feedback;
    let allowed = server
        .visitors
        .allow(&visitor, Action::Feedback, &proof.token, &proof.trap);
    match allowed {
        // The bot does not have to know that nobody reads this.
        Err(Refusal::Honeypot) => return Ok(StatusCode::NO_CONTENT),
        allowed => allowed?,
    }
    if answers.iter().all(|answer| answer.trim().is_empty()) {
        return Err(No::request("The feedback is empty."));
    }
    let edition = match server.variant {
        Variant::Standard => "generic",
        Variant::Msl => "MSL",
        Variant::Gem => "GEM",
    };
    let now = ZonedDateTime::now();
    let (subject, text) = texts::feedback(
        &answers,
        edition,
        &server.instance_title,
        &german_time(&now),
    );
    let mail = Mail {
        to: server.feedback_address.clone().map(Mailbox::from),
        from: "RELMO Feedback System",
        reply_to: None,
        subject,
        text: text.clone(),
        html: None,
        files: Vec::new(),
    };
    let Err(error) = server.mailer.send(mail).await else {
        return Ok(StatusCode::NO_CONTENT);
    };
    let name = format!(
        "{}-{}.txt",
        now.strftime("%Y-%m-%d_%H-%M-%S"),
        storage::random_id()
    );
    let backup = server.feedback_dir.join(name);
    match storage::write(&backup, text.as_bytes()) {
        Ok(()) => tracing::error!("feedback is only in {}: {error}", backup.display()),
        Err(second) => tracing::error!("feedback is lost: {error}, {second}"),
    }
    let contact = server.repository_email.clone();
    let message = format!(
        "Sorry, we had an issue sending your feedback. You can reach out to us directly at {contact}."
    );
    let reason = Reason::MailFailed { id: None, contact };
    Err(No::new(StatusCode::BAD_GATEWAY, reason, message))
}

/// Writes to the log how the form is used, without saying by whom.
async fn event(Json(event): Json<Event>) -> StatusCode {
    let Event {
        kind,
        status,
        seconds,
    } = event;
    // Formatted with "?", so nobody can write lines of their own into the log.
    tracing::info!(target: "relmo::form", ?kind, ?status, ?seconds, "page event");
    StatusCode::NO_CONTENT
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_names_are_plain() {
        assert_eq!(plain("Müller", "unknown"), "Mueller");
        assert_eq!(plain("Mu\u{308}ller", "unknown"), "Mueller");
        assert_eq!(plain("Rémy-Łuk", "unknown"), "Remy-_uk");
        assert_eq!(plain("  a /  b?? ", "unknown"), "a_b");
        assert_eq!(plain("地震", "untitled"), "untitled");
    }

    #[test]
    fn data_can_be_on_the_web_or_on_an_ftp_server() {
        let check = |typed: &str| check_data_url(typed).ok();
        assert_eq!(check("  ").as_deref(), Some(""));
        assert_eq!(
            check("nextcloud.gfz.de/s/a").as_deref(),
            Some("https://nextcloud.gfz.de/s/a")
        );
        assert_eq!(
            check("ftp://ftp.gfz.de/a b").as_deref(),
            Some("ftp://ftp.gfz.de/a%20b")
        );
        assert_eq!(check("javascript://alert(1)"), None);
        assert_eq!(check("https://"), None);
    }

    #[test]
    fn the_content_decides_about_the_type() {
        let check = |content: &[u8]| {
            recognise(content.to_vec())
                .map(|description| description.extension)
                .ok()
        };
        assert_eq!(check(b"%PDF-1.7 ..."), Some("pdf"));
        assert_eq!(check(b"\xD0\xCF\x11\xE0\xA1\xB1\x1A\xE1"), Some("doc"));
        assert_eq!(check(b"<html>"), None);
        assert_eq!(check(&[b'%'; LARGEST_DESCRIPTION + 1]), None);
    }
}
