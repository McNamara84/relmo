//! Submitting a dataset and sending feedback, from the form to the mail.

mod support;

use std::fs;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::Router;
use axum::body::Body;
use axum::http::{HeaderMap, Request, StatusCode, header};
use http_body_util::BodyExt;
use relmo_core::config::Variant;
use relmo_core::import;
use relmo_server::{Delivery, Limits, Security, Settings, Smtp, app};
use serde_json::{Value, json};
use support::{API_KEY, Folder, Upstream, decode_base64};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};
use tower::ServiceExt;

const CURATORS: &str = "curators@gfz.example";
const ICGEM: &str = "icgem@gfz.example";

#[derive(Clone, Debug)]
struct Received {
    to: String,
    content: String,
}

/// A mail server that keeps everything. It does not know anybody called "nobody".
#[derive(Clone, Default)]
struct Mailbox(Arc<Mutex<Vec<Received>>>);

impl Mailbox {
    async fn open() -> (Self, u16) {
        let mailbox = Self::default();
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let shared = mailbox.clone();
        tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                tokio::spawn(shared.clone().talk(stream));
            }
        });
        (mailbox, port)
    }

    async fn talk(self, stream: TcpStream) {
        let mut stream = BufReader::new(stream);
        stream.write_all(b"220 test\r\n").await.unwrap();
        let mut to = String::new();
        let mut line = String::new();
        while stream.read_line(&mut line).await.is_ok_and(|read| read > 0) {
            let command = line.trim_end().to_owned();
            line.clear();
            let answer = if let Some(address) = command.strip_prefix("RCPT TO:") {
                to = address.trim_matches(['<', '>']).to_owned();
                if to.starts_with("nobody@") {
                    "550 unknown"
                } else {
                    "250 ok"
                }
            } else if command == "DATA" {
                stream.write_all(b"354 go\r\n").await.unwrap();
                let mut content = String::new();
                while !content.ends_with("\r\n.\r\n") {
                    stream.read_line(&mut content).await.unwrap();
                }
                let to = to.clone();
                self.0.lock().unwrap().push(Received { to, content });
                "250 ok"
            } else if command == "QUIT" {
                stream.write_all(b"221 bye\r\n").await.unwrap();
                return;
            } else {
                "250 ok"
            };
            let answer = format!("{answer}\r\n");
            stream.write_all(answer.as_bytes()).await.unwrap();
        }
    }

    /// Everything that has arrived since the last call.
    fn take(&self) -> Vec<Received> {
        std::mem::take(&mut self.0.lock().unwrap())
    }
}

impl Received {
    /// A line of the header with everything that is written in Base64 made readable.
    fn header(&self, name: &str) -> String {
        let (header, _) = self.content.split_once("\r\n\r\n").unwrap();
        let header = header.replace("\r\n ", " ");
        let mut lines = header.lines();
        let line = lines.find_map(|line| line.strip_prefix(name)?.strip_prefix(": "));
        let line = line.expect(name).replace("?= =?utf-8?b?", "?==?utf-8?b?");
        let mut parts = line.split("=?utf-8?b?");
        let mut text = parts.next().unwrap().to_owned();
        for part in parts {
            let (encoded, rest) = part.split_once("?=").unwrap();
            text += &String::from_utf8(decode_base64(encoded)).unwrap();
            text += rest;
        }
        text
    }

    /// Name and content of an attachment.
    fn file(&self, index: usize) -> (String, Vec<u8>) {
        let mut parts = self.content.split("Content-Disposition: attachment;");
        let part = parts.nth(index + 1).expect("another attachment");
        let (header, rest) = part.split_once("\r\n\r\n").unwrap();
        let (_, name) = header.split_once("Content-Type:").unwrap();
        let (_, name) = name.split_once("name=\"").unwrap();
        let (name, _) = name.split_once('"').unwrap();
        let (content, _) = rest.split_once("\r\n--").unwrap();
        (name.to_owned(), decode_base64(&content.replace("\r\n", "")))
    }
}

struct Browser {
    relmo: Router,
    mailbox: Mailbox,
    folder: Folder,
    _upstream: Arc<Upstream>,
    cookie: String,
    token: String,
}

impl Browser {
    async fn open() -> Self {
        Self::open_with(|_| {}).await
    }

    async fn open_with(change: impl FnOnce(&mut Settings)) -> Self {
        let upstream = Upstream::start().await;
        let (mailbox, port) = Mailbox::open().await;
        let folder = Folder::new();
        let mut settings = Settings {
            mail: Delivery::Smtp(Smtp {
                host: "127.0.0.1".to_owned(),
                port,
                security: Security::None,
                login: None,
                sender: "relmo@gfz.example".parse().unwrap(),
            }),
            submission_address: Some(CURATORS.parse().unwrap()),
            feedback_address: Some("feedback@gfz.example".parse().unwrap()),
            limits: Limits {
                time_for_submission: Duration::ZERO,
                time_for_feedback: Duration::ZERO,
                ..Limits::default()
            },
            ..folder.settings(&upstream)
        };
        change(&mut settings);
        let mut browser = Self {
            relmo: app(settings).unwrap(),
            mailbox,
            folder,
            _upstream: upstream,
            cookie: String::new(),
            token: String::new(),
        };
        let (status, headers, start) = browser.send(Request::get("/api/form/start"), "").await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(headers[header::CACHE_CONTROL], "no-store");
        let cookie = headers[header::SET_COOKIE].to_str().unwrap();
        browser.cookie = cookie.split(';').next().unwrap().to_owned();
        browser.token = start["token"].as_str().unwrap().to_owned();
        browser
    }

    async fn send(
        &self,
        request: axum::http::request::Builder,
        body: impl Into<Body>,
    ) -> (StatusCode, HeaderMap, Value) {
        let request = request
            .header(header::COOKIE, &self.cookie)
            .body(body.into())
            .unwrap();
        let response = self.relmo.clone().oneshot(request).await.unwrap();
        let (parts, body) = response.into_parts();
        let body = body.collect().await.unwrap().to_bytes();
        let value = serde_json::from_slice(&body)
            .unwrap_or_else(|_| String::from_utf8_lossy(&body).into_owned().into());
        (parts.status, parts.headers, value)
    }

    async fn submit(&self, submission: &Value, description: &[u8]) -> (StatusCode, Value) {
        let mut body =
            b"--x\r\nContent-Disposition: form-data; name=\"submission\"\r\n\r\n".to_vec();
        body.extend(submission.to_string().as_bytes());
        body.extend(b"\r\n--x\r\nContent-Disposition: form-data; name=\"description\"; filename=\"../a.exe\"\r\n\r\n");
        body.extend(description);
        body.extend(b"\r\n--x--\r\n");
        let request = Request::post("/api/form/submit")
            .header(header::CONTENT_TYPE, "multipart/form-data; boundary=x");
        let (status, _, answer) = self.send(request, body).await;
        (status, answer)
    }

    async fn feedback(&self, feedback: &Value) -> StatusCode {
        let request =
            Request::post("/api/form/feedback").header(header::CONTENT_TYPE, "application/json");
        self.send(request, feedback.to_string()).await.0
    }

    /// A submission without mistakes.
    fn submission(&self) -> Value {
        json!({
            "proof": { "token": self.token, "trap": "" },
            "weeks": 2,
            "dataUrl": "nextcloud.gfz.example/s/abc",
            "dataset": {
                "year": "2026",
                "resourceType": "Dataset",
                "language": "en",
                "titles": [{ "type": "MainTitle", "text": "Tides & <waves> of the North Sea in winter" }],
                "license": {
                    "identifier": "CC-BY-4.0",
                    "name": "something else",
                    "schemeUri": "https://spdx.org/licenses/"
                },
                "authors": [
                    { "type": "person", "lastName": "Müller", "firstName": "Eva",
                      "isContact": true, "email": "eva@gfz.example" },
                    { "type": "person", "lastName": "Doe", "firstName": "Jane",
                      "isContact": true, "email": "nobody@gfz.example" }
                ],
                "descriptions": [{ "type": "Abstract", "text": "About the sea." }],
                "freeKeywords": ["tide"]
            }
        })
    }
}

#[tokio::test]
async fn a_submission_reaches_the_curators() {
    let browser = Browser::open().await;
    let (status, answer) = browser
        .submit(&browser.submission(), b"%PDF-1.7 \n text")
        .await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    assert_eq!(
        answer,
        json!({ "id": 1, "simulated": false, "unconfirmed": ["nobody@gfz.example"] })
    );

    let mails = browser.mailbox.take();
    let recipients: Vec<_> = mails.iter().map(|mail| mail.to.as_str()).collect();
    assert_eq!(recipients, [CURATORS, "eva@gfz.example"]);
    // The curators answer the first contact, everybody else the institution.
    let reply_to = mails.iter().map(|mail| mail.header("Reply-To"));
    assert_eq!(
        reply_to.collect::<Vec<_>>(),
        ["Eva Müller <eva@gfz.example>", "RELMO <relmo@gfz.example>"]
    );
    assert_eq!(
        mails[0].header("Subject"),
        "1 Eva Müller Tides & <waves> of the North Sea in winter"
    );
    let (name, xml) = mails[0].file(0);
    assert!(
        name.starts_with("metadata1-Mueller-Tides_waves_of_the_North_S-"),
        "{name}"
    );
    assert!(name.ends_with(".xml"), "{name}");
    let xml = String::from_utf8(xml).unwrap();
    assert!(xml.contains(r#"dateType="Submitted""#));
    let dataset = import::read(&xml).unwrap().dataset;
    assert_eq!(
        dataset.titles[0].text,
        "Tides & <waves> of the North Sea in winter"
    );
    // The data of the license come from ERNIE.
    let license = dataset.license.unwrap();
    assert_eq!(
        license.name,
        "Creative Commons Attribution 4.0 International"
    );
    let (name, pdf) = mails[0].file(1);
    assert_eq!(name, "data-description.pdf");
    assert_eq!(pdf, b"%PDF-1.7 \n text");

    let stored = browser.folder.0.join("storage/submissions/1.json");
    let stored: Value = serde_json::from_slice(&fs::read(stored).unwrap()).unwrap();
    assert_eq!(stored["dataUrl"], "https://nextcloud.gfz.example/s/abc");
    assert_eq!(stored["weeks"], 2);

    // Curators can fetch it again, and the next form suggests the keyword.
    let export = |path: &str| {
        Request::get(format!("/api/v2/dataset/export/1/{path}")).header("X-API-Key", API_KEY)
    };
    let (status, headers, body) = browser.send(export("iso/download"), "").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        headers[header::CONTENT_TYPE],
        "application/xml; charset=utf-8"
    );
    assert_eq!(
        headers[header::CONTENT_DISPOSITION],
        "attachment; filename=\"dataset_1_iso.xml\""
    );
    assert!(body.as_str().unwrap().contains("Tides &amp; &lt;waves&gt;"));
    let (_, headers, body) = browser.send(export("all/download"), "").await;
    assert_eq!(headers[header::CONTENT_TYPE], "application/octet-stream");
    assert!(!body.as_str().unwrap().contains("Submitted"));
    let (_, headers, _) = browser.send(export("jsonld"), "").await;
    assert_eq!(
        headers[header::CONTENT_TYPE],
        "application/ld+json; charset=utf-8"
    );
    let without_key = Request::get("/api/v2/dataset/export/1/all");
    let (status, ..) = browser.send(without_key, "").await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let keywords = Request::get("/api/v2/vocabs/freekeywords/uncurated");
    let (.., keywords) = browser.send(keywords, "").await;
    assert_eq!(keywords, json!([{ "free_keyword": "tide" }]));
}

#[tokio::test]
async fn mistakes_are_refused_before_anything_is_saved() {
    let browser = Browser::open().await;
    for (place, value, reason) in [
        ("/proof/token", json!("wrong"), json!({ "kind": "token" })),
        ("/proof/trap", json!("spam"), json!({ "kind": "request" })),
        ("/dataset/year", json!("26"), json!({ "kind": "dataset" })),
        (
            "/dataset/license/identifier",
            json!("MIT"),
            json!({ "kind": "licenseNotAllowed" }),
        ),
        (
            "/dataset/license/schemeUri",
            json!("https://other.example/"),
            json!({ "kind": "licenseNotAllowed" }),
        ),
        (
            "/dataset/resourceType",
            json!("Collection"),
            json!({ "kind": "licensesUnavailable" }),
        ),
        (
            "/dataUrl",
            json!("javascript://alert(1)"),
            json!({ "kind": "dataUrl" }),
        ),
        (
            "/dataset/doi",
            json!("10.5880/unknown"),
            json!({ "kind": "unknownDoi" }),
        ),
        (
            "/dataset/doi",
            json!("10.5880/upstream.error"),
            json!({ "kind": "uncheckedDoi" }),
        ),
    ] {
        let mut submission = browser.submission();
        submission["dataset"]["doi"] = json!("");
        *submission.pointer_mut(place).unwrap() = value;
        let (status, answer) = browser.submit(&submission, b"").await;
        assert!(
            status.is_client_error() || status.is_server_error(),
            "{place}"
        );
        assert_eq!(answer["reason"], reason, "{answer}");
        assert!(!answer["message"].as_str().unwrap().is_empty());
        if place == "/dataset/year" {
            let issue = json!({ "place": "dataset", "mistake": "year" });
            assert_eq!(answer["issues"], json!([issue]));
        }
    }
    let (status, answer) = browser.submit(&browser.submission(), b"MZ").await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(answer["reason"]["kind"], "descriptionType");

    assert!(browser.mailbox.take().is_empty());
    assert!(!browser.folder.0.join("storage/submissions").exists());
}

#[tokio::test]
async fn a_published_doi_gets_the_next_version() {
    let browser = Browser::open().await;
    let mut submission = browser.submission();
    submission["dataset"]["doi"] = json!("10.5880/gfz.1.2.2026.001");
    submission["dataset"]["version"] = json!("7.5");
    let (status, answer) = browser.submit(&submission, b"").await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(answer["reason"]["kind"], "wrongVersion");
    let expected = answer["reason"]["expected"].clone();

    submission["dataset"]["version"] = json!("");
    let (status, answer) = browser.submit(&submission, b"").await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    let stored = browser.folder.0.join("storage/submissions/1.json");
    let stored: Value = serde_json::from_slice(&fs::read(stored).unwrap()).unwrap();
    assert_eq!(stored["dataset"]["version"], expected);
}

/// The edition for models of the gravity field with a model that has no mistakes.
async fn gem(change: impl FnOnce(&mut Settings)) -> (Browser, Value) {
    let browser = Browser::open_with(|settings| {
        settings.variant = Variant::Gem;
        settings.icgem.address = ICGEM.parse().unwrap();
        change(settings);
    })
    .await;
    let mut submission = browser.submission();
    submission["dataset"]["gravity"] = json!({
        "type": "Static",
        "representation": "Spherical harmonics",
        "fileFormat": "icgem1.0",
        "name": "GOCO06s",
        "tideSystem": "Zero-tide",
        "degree": "300",
        "errors": "Formal",
        "radius": "6378136.3",
        "gravityConstant": "3.986004415E+14",
        "sources": [{ "type": "Satellite" }]
    });
    (browser, submission)
}

const TITLE: &str = "GOCO06s: Tides & <waves> of the North Sea in winter";

#[tokio::test]
async fn a_model_without_a_doi_goes_to_the_curators_and_to_icgem() {
    let (browser, submission) = gem(|_| {}).await;
    let (status, answer) = browser.submit(&submission, b"").await;
    assert_eq!(status, StatusCode::OK, "{answer}");

    let mails = browser.mailbox.take();
    let recipients: Vec<_> = mails.iter().map(|mail| mail.to.as_str()).collect();
    assert_eq!(recipients, [CURATORS, ICGEM, "eva@gfz.example"]);
    let files = [&mails[0], &mails[1]].map(|mail| String::from_utf8(mail.file(0).1).unwrap());
    let [for_curators, for_icgem] = files
        .each_ref()
        .map(|file| import::read(file).unwrap().dataset);
    assert!(for_curators.gravity.is_none());
    assert_eq!(for_icgem.gravity.unwrap().name, "GOCO06s");
    assert_eq!(for_curators.titles[0].text, TITLE);
    let title = TITLE
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    assert!(files[1].contains(&title), "{}", files[1]);
    for dataset in [&for_curators, &import::read(&files[1]).unwrap().dataset] {
        let names = dataset
            .contributors
            .iter()
            .map(|it| it.party.display_name());
        assert_eq!(
            names.collect::<Vec<_>>(),
            ["Ince, E. Sinem", "Reißland, Sven"]
        );
        assert_eq!(dataset.keywords.len(), 2);
    }
    let submitted = r#"dateType="Submitted""#;
    assert!(files[0].contains(submitted) && !files[1].contains(submitted));

    let export = |key| Request::get("/api/v2/dataset/icgem_export/1").header("X-API-Key", key);
    let (status, _, body) = browser.send(export(API_KEY), "").await;
    assert_eq!(status, StatusCode::OK);
    assert!(body.as_str().unwrap().contains("harmonicCoefficientsModel"));
    let (status, ..) = browser.send(export("wrong"), "").await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn a_model_with_a_doi_only_goes_to_icgem() {
    let (browser, mut submission) = gem(|settings| {
        settings.icgem.confirms_submissions = false;
    })
    .await;
    // Not from GFZ and unknown to DataCite.
    submission["dataset"]["doi"] = json!("10.1594/unknown");
    let (status, answer) = browser.submit(&submission, b"%PDF-1.7\n").await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    assert_eq!(answer["unconfirmed"], json!([]));
    let mails = browser.mailbox.take();
    assert_eq!(mails.len(), 1);
    assert_eq!(mails[0].to, ICGEM);
    assert_eq!(mails[0].file(1).0, "data-description.pdf");
}

#[tokio::test]
async fn mistakes_in_a_model_are_refused() {
    let (browser, mut submission) = gem(|settings| {
        settings.icgem.address = "nobody@gfz.example".parse().unwrap();
    })
    .await;
    let model = submission["dataset"]["gravity"].take();
    let (status, answer) = browser.submit(&submission, b"").await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    let first = json!({ "place": "dataset", "mistake": "modelType" });
    assert_eq!(answer["issues"][0], first);

    submission["dataset"]["gravity"] = model;
    let (status, answer) = browser.submit(&submission, b"").await;
    assert_eq!(status, StatusCode::BAD_GATEWAY);
    assert_eq!(answer["reason"]["contact"], "nobody@gfz.example");
}

#[tokio::test]
async fn other_editions_have_no_icgem_export() {
    let browser = Browser::open().await;
    browser.submit(&browser.submission(), b"").await;
    let request = Request::get("/api/v2/dataset/icgem_export/1").header("X-API-Key", API_KEY);
    let (status, ..) = browser.send(request, "").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn a_failed_mail_does_not_lose_the_submission() {
    let browser = Browser::open_with(|settings| {
        settings.submission_address = Some("nobody@gfz.example".parse().unwrap());
    })
    .await;
    let (status, answer) = browser.submit(&browser.submission(), b"").await;
    assert_eq!(status, StatusCode::BAD_GATEWAY);
    assert_eq!(
        answer["reason"],
        json!({ "kind": "mailFailed", "id": 1, "contact": "nobody@gfz.example" })
    );
    assert!(
        browser
            .folder
            .0
            .join("storage/submissions/1.json")
            .is_file()
    );
    // Nobody is thanked for a submission that the curators do not know about.
    assert!(browser.mailbox.take().is_empty());
}

#[tokio::test]
async fn mail_can_be_simulated() {
    let browser = Browser::open_with(|settings| settings.mail = Delivery::Simulated).await;
    let (status, answer) = browser.submit(&browser.submission(), b"").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        answer,
        json!({ "id": 1, "simulated": true, "unconfirmed": [] })
    );
    assert!(browser.mailbox.take().is_empty());
}

#[tokio::test]
async fn feedback_is_sent_or_kept() {
    let browser = Browser::open().await;
    let mut feedback = json!({
        "proof": { "token": browser.token, "trap": "" },
        "answers": ["Great", "", "", "", "", "", "Faster maps"],
    });
    assert_eq!(browser.feedback(&feedback).await, StatusCode::NO_CONTENT);
    let mails = browser.mailbox.take();
    assert_eq!(mails[0].to, "feedback@gfz.example");
    assert!(mails[0].content.contains("Faster maps"));

    // Bots do not notice that nobody reads their feedback.
    feedback["proof"]["trap"] = json!("spam");
    assert_eq!(browser.feedback(&feedback).await, StatusCode::NO_CONTENT);
    assert!(browser.mailbox.take().is_empty());

    feedback["proof"]["trap"] = json!("");
    feedback["answers"][0] = json!("");
    feedback["answers"][6] = json!("");
    assert_eq!(browser.feedback(&feedback).await, StatusCode::BAD_REQUEST);

    let browser = Browser::open_with(|settings| settings.feedback_address = None).await;
    feedback["proof"]["token"] = json!(browser.token);
    feedback["answers"][0] = json!("Great");
    assert_eq!(browser.feedback(&feedback).await, StatusCode::BAD_GATEWAY);
    let mut kept = fs::read_dir(browser.folder.0.join("storage/feedback")).unwrap();
    let kept = fs::read_to_string(kept.next().unwrap().unwrap().path()).unwrap();
    assert!(kept.contains("Great"));
}

#[tokio::test]
async fn too_many_submissions_are_refused() {
    let browser = Browser::open_with(|settings| settings.limits.submissions = 1).await;
    let submission = browser.submission();
    assert_eq!(browser.submit(&submission, b"").await.0, StatusCode::OK);
    let (status, answer) = browser.submit(&submission, b"").await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(answer["reason"]["kind"], "tooManyRequests");
}

#[tokio::test]
async fn the_cookie_only_belongs_to_this_instance() {
    let browser = Browser::open().await;
    let request = Request::get("/api/form/start")
        .header("X-Forwarded-Prefix", "/relmo-msl")
        .header("X-Forwarded-Proto", "https");
    let request = request.body(Body::empty()).unwrap();
    let response = browser.relmo.clone().oneshot(request).await.unwrap();
    let cookie = response.headers()[header::SET_COOKIE].to_str().unwrap();
    let (_, attributes) = cookie.split_once("; ").unwrap();
    assert_eq!(
        attributes,
        "Path=/relmo-msl/; HttpOnly; SameSite=Lax; Secure"
    );
    // ERNIE and other programs do not need one.
    let request = Request::get("/api/v2/vocabs/languages");
    let (_, headers, _) = browser.send(request, "").await;
    assert!(!headers.contains_key(header::SET_COOKIE));
}

#[tokio::test]
async fn visits_are_logged_without_an_answer() {
    let browser = Browser::open().await;
    let send = |body: Value| {
        let request =
            Request::post("/api/form/event").header(header::CONTENT_TYPE, "application/json");
        browser.send(request, body.to_string())
    };
    let event = json!({ "kind": "save", "status": "ok\nfake", "seconds": 12.5 });
    assert_eq!(send(event).await.0, StatusCode::NO_CONTENT);
    let unknown = json!({ "kind": "something" });
    assert_eq!(send(unknown).await.0, StatusCode::UNPROCESSABLE_ENTITY);
}
