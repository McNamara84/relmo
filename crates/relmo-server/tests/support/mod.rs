//! What several tests need: a stand-in for the other services and a RELMO with
//! directories of its own.
#![allow(dead_code, reason = "no test uses all of it")]

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use axum::Router;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode, Uri};
use axum::response::{IntoResponse, Response};
use relmo_server::{Access, Secret, Services, Settings};
use serde_json::Value;

pub const API_KEY: &str = "relmo-contract-key";

pub fn directory() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/contract")
}

pub fn read<T: serde::de::DeserializeOwned>(name: &str) -> T {
    let path = directory().join(name);
    let text = fs::read(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    serde_json::from_slice(&text).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

/// Plays ERNIE, DataCite, Crossref, Zenodo, TimeZoneDB and GitHub.
pub struct Upstream {
    pub address: String,
    answers: Value,
    state: Mutex<String>,
}

impl Upstream {
    pub async fn start() -> Arc<Self> {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let upstream = Arc::new(Self {
            address: format!("http://{}", listener.local_addr().unwrap()),
            answers: read("upstream.json"),
            state: Mutex::new("up".to_owned()),
        });
        let service = Router::new()
            .fallback(Self::answer)
            .with_state(upstream.clone());
        tokio::spawn(async move { axum::serve(listener, service).await });
        upstream
    }

    /// "up", "down" or another key of `upstream.json`.
    pub fn change(&self, state: &str) {
        *self.state.lock().unwrap() = state.to_owned();
    }

    async fn answer(State(upstream): State<Arc<Self>>, uri: Uri, headers: HeaderMap) -> Response {
        let state = upstream.state.lock().unwrap().clone();
        if state == "down" {
            return StatusCode::SERVICE_UNAVAILABLE.into_response();
        }
        let has_key = headers
            .get("x-api-key")
            .is_some_and(|key| key == "ernie-key");
        if uri.path().starts_with("/ernie/") && !has_key {
            return StatusCode::UNAUTHORIZED.into_response();
        }
        let address = uri.path_and_query().unwrap().as_str();
        let find = |state: &str| upstream.answers[state].get(address);
        let Some(answer) = find(&state).or_else(|| find("up")) else {
            return StatusCode::NOT_FOUND.into_response();
        };
        let status = answer["status"].as_u64().unwrap_or(200);
        let body = if let Some(content) = answer["base64"].as_str() {
            decode_base64(content)
        } else if let Some(text) = answer["text"].as_str() {
            text.as_bytes().to_vec()
        } else {
            let text = answer["body"].to_string();
            text.replace("{upstream}", &upstream.address).into_bytes()
        };
        (StatusCode::from_u16(status as u16).unwrap(), body).into_response()
    }
}

pub fn decode_base64(text: &str) -> Vec<u8> {
    const DIGITS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut bytes = Vec::new();
    let (mut buffer, mut bits) = (0u32, 0);
    for digit in text.bytes().filter(|byte| *byte != b'=') {
        let value = DIGITS.iter().position(|known| *known == digit).unwrap();
        buffer = buffer << 6 | value as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            bytes.push((buffer >> bits) as u8);
        }
    }
    bytes
}

/// A directory that disappears after the test.
pub struct Folder(pub PathBuf);

impl Folder {
    /// With everything that the server needs to start.
    pub fn new() -> Self {
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let count = COUNT.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!("relmo-{}-{count}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        for name in ["dist", "lang", "storage/cache"] {
            fs::create_dir_all(root.join(name)).unwrap();
        }
        fs::write(root.join("dist/build.json"), r#"{"assets": "app-test"}"#).unwrap();
        fs::write(root.join("lang/en.json"), "{}").unwrap();
        Self(root)
    }

    /// Settings for this directory and the stand-in.
    pub fn settings(&self, upstream: &Upstream) -> Settings {
        let Self(root) = self;
        let service = |name: &str| format!("{}/{name}", upstream.address);
        Settings {
            web_dir: root.join("dist"),
            lang_dir: root.join("lang"),
            data_dir: root.join("data"),
            storage_dir: root.join("storage"),
            cache_dir: root.join("storage/cache"),
            drafts_dir: root.join("storage/drafts"),
            ernie: Some(Access {
                url: service("ernie"),
                key: "ernie-key".to_owned(),
            }),
            services: Services {
                datacite: service("datacite"),
                crossref: service("crossref"),
                zenodo: service("zenodo"),
                timezonedb: service("timezonedb"),
                msl_vocabularies: service("msl"),
            },
            api_key: Some(Secret(API_KEY.to_owned())),
            timezone_key: Some(Secret("timezone-key".to_owned())),
            ..Settings::default()
        }
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
