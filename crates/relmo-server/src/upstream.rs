//! Requests to ERNIE, DataCite and the other services that the server asks.

use std::time::Duration;

use reqwest::StatusCode;
use reqwest::header::{ACCEPT, HeaderMap, HeaderName, HeaderValue};
use reqwest::redirect::Policy;

const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);

/// Addresses of the public services. Tests replace them.
#[derive(Clone, Debug)]
pub struct Services {
    pub datacite: String,
    pub crossref: String,
    pub zenodo: String,
    pub timezonedb: String,
    pub msl_vocabularies: String,
}

impl Default for Services {
    fn default() -> Self {
        Self {
            datacite: "https://api.datacite.org".to_owned(),
            crossref: "https://api.crossref.org".to_owned(),
            zenodo: "https://zenodo.org".to_owned(),
            timezonedb: "https://api.timezonedb.com".to_owned(),
            msl_vocabularies: "https://raw.githubusercontent.com/UtrechtUniversity/msl_vocabularies/main/vocabularies/combined/editor".to_owned(),
        }
    }
}

#[derive(Clone)]
pub struct Client {
    http: reqwest::Client,
}

pub struct Answer {
    pub status: StatusCode,
    pub body: Vec<u8>,
}

impl Answer {
    pub fn json<T: serde::de::DeserializeOwned>(&self) -> Option<T> {
        serde_json::from_slice(&self.body).ok()
    }
}

/// The service did not answer.
#[derive(Debug)]
pub struct Unreachable {
    pub is_timeout: bool,
    pub message: String,
}

impl From<reqwest::Error> for Unreachable {
    fn from(error: reqwest::Error) -> Self {
        // The address can contain an API key and must not reach the log.
        let error = error.without_url();
        let mut message = error.to_string();
        let mut source = std::error::Error::source(&error);
        while let Some(cause) = source {
            message = format!("{message}: {cause}");
            source = cause.source();
        }
        Self {
            is_timeout: error.is_timeout(),
            message,
        }
    }
}

impl Client {
    pub fn new() -> Result<Self, String> {
        let agent = concat!(
            "RELMO/",
            env!("CARGO_PKG_VERSION"),
            " (+https://github.com/McNamara84/relmo)"
        );
        reqwest::Client::builder()
            .user_agent(agent)
            .connect_timeout(CONNECT_TIMEOUT)
            .redirect(Policy::limited(5))
            .build()
            .map(|http| Self { http })
            .map_err(|error| format!("cannot set up requests to other services: {error}"))
    }

    pub async fn get(&self, address: &str, timeout: Duration) -> Result<Answer, Unreachable> {
        self.get_with(address, timeout, HeaderMap::new()).await
    }

    /// Sends the key in the way that ERNIE expects.
    pub async fn get_with_key(
        &self,
        address: &str,
        key: &str,
        timeout: Duration,
    ) -> Result<Answer, Unreachable> {
        let mut headers = HeaderMap::new();
        let mut key = HeaderValue::from_str(key).map_err(|_| Unreachable {
            is_timeout: false,
            message: "the API key contains characters that are not allowed in a header".to_owned(),
        })?;
        key.set_sensitive(true);
        headers.insert(HeaderName::from_static("x-api-key"), key);
        self.get_with(address, timeout, headers).await
    }

    async fn get_with(
        &self,
        address: &str,
        timeout: Duration,
        headers: HeaderMap,
    ) -> Result<Answer, Unreachable> {
        let response = self
            .http
            .get(address)
            .headers(headers)
            // Archives are welcome, too.
            .header(ACCEPT, "application/json, */*;q=0.5")
            .timeout(timeout)
            .send()
            .await?;
        Ok(Answer {
            status: response.status(),
            body: response.bytes().await?.to_vec(),
        })
    }
}

/// Writes a value so that it fits into one part of an address.
pub fn encode(value: &str) -> String {
    let mut encoded = String::with_capacity(value.len());
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || b"-_.~".contains(&byte) {
            encoded.push(char::from(byte));
        } else {
            encoded.push_str(&format!("%{byte:02X}"));
        }
    }
    encoded
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_doi_becomes_one_part_of_the_address() {
        assert_eq!(encode("10.5880/GFZ.1 ü"), "10.5880%2FGFZ.1%20%C3%BC");
    }
}
