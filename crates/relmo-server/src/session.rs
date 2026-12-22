//! Recognises a browser again and keeps bots away.
//!
//! A visitor gets a cookie with a random number. Drafts belong to that number. For
//! everything that sends mail the server also remembers a token against forged requests,
//! when the visitor started and how often they already sent something. That part is lost
//! with a restart; the form then has to ask for a new token.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use axum::extract::{FromRequestParts, State};
use axum::http::request::Parts;
use axum::http::{HeaderMap, HeaderValue, header};
use axum::middleware::Next;
use axum::response::Response;

use crate::base_path::BasePath;
use crate::storage;

const COOKIE: &str = "relmo_session";

/// How long a visitor is remembered who does nothing. Filling in the form takes hours.
const VISIT: Duration = Duration::from_secs(24 * 60 * 60);

/// The number of a browser. It is a secret between the browser and us.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct SessionId(String);

impl SessionId {
    fn new() -> Self {
        Self(storage::random_id())
    }

    /// Only what we could have given out, because drafts use it as the name of a directory.
    fn parse(value: &str) -> Option<Self> {
        storage::is_id(value).then(|| Self(value.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl<S: Sync> FromRequestParts<S> for SessionId {
    type Rejection = std::convert::Infallible;

    async fn from_request_parts(parts: &mut Parts, _: &S) -> Result<Self, Self::Rejection> {
        // Only missing where `remember_browser` does not run. Then nothing is remembered.
        let id = parts.extensions.get::<Self>().cloned();
        Ok(id.unwrap_or_else(Self::new))
    }
}

/// Finds the number of the browser or gives it one.
pub async fn remember_browser(
    State(base_path): State<Option<BasePath>>,
    mut request: axum::extract::Request,
    next: Next,
) -> Response {
    let known = cookie(request.headers());
    let is_new = known.is_none();
    let id = known.unwrap_or_else(SessionId::new);
    let new_cookie = is_new.then(|| set_cookie(&id, base_path.as_ref(), request.headers()));
    request.extensions_mut().insert(id);
    let mut response = next.run(request).await;
    if let Some(cookie) = new_cookie.and_then(|cookie| HeaderValue::from_str(&cookie).ok()) {
        response.headers_mut().append(header::SET_COOKIE, cookie);
    }
    response
}

fn cookie(headers: &HeaderMap) -> Option<SessionId> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|cookies| cookies.to_str().ok())
        .flat_map(|cookies| cookies.split(';'))
        .filter_map(|cookie| cookie.trim().split_once('='))
        .find(|(name, _)| *name == COOKIE)
        .and_then(|(_, value)| SessionId::parse(value))
}

fn set_cookie(id: &SessionId, base_path: Option<&BasePath>, headers: &HeaderMap) -> String {
    let header = |name: &str| headers.get(name).and_then(|value| value.to_str().ok());
    let prefix = || header("x-forwarded-prefix").and_then(|prefix| prefix.parse().ok());
    let path = base_path.cloned().or_else(prefix).unwrap_or_default();
    let secure = if header("x-forwarded-proto") == Some("https") {
        "; Secure"
    } else {
        ""
    };
    format!(
        "{COOKIE}={}; Path={}; HttpOnly; SameSite=Lax{secure}",
        id.as_str(),
        path.as_str()
    )
}

/// What a visitor can send.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Action {
    Submit,
    Feedback,
}

/// Why a request was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// A field was filled in that people cannot see.
    Honeypot,
    Token,
    TooMany,
    TooFast,
}

#[derive(Clone, Debug)]
pub struct Limits {
    pub submissions: usize,
    pub feedbacks: usize,
    /// The time in which so many are allowed.
    pub window: Duration,
    /// How long the form has to be open before something can be sent.
    pub time_for_submission: Duration,
    pub time_for_feedback: Duration,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            submissions: 30,
            feedbacks: 3,
            window: Duration::from_secs(60 * 60),
            time_for_submission: Duration::from_secs(3),
            time_for_feedback: Duration::from_secs(2),
        }
    }
}

struct Visitor {
    token: String,
    seen: Instant,
    /// The first visit or the last thing that was sent.
    started: Instant,
    sent: Vec<(Action, Instant)>,
}

pub struct Visitors {
    limits: Limits,
    known: Mutex<HashMap<SessionId, Visitor>>,
}

impl Visitors {
    pub fn new(limits: Limits) -> Self {
        Self {
            limits,
            known: Mutex::default(),
        }
    }

    /// Returns the token that the form has to send, always the same one for a visitor.
    pub fn token(&self, id: &SessionId) -> String {
        let now = Instant::now();
        let mut known = self.known.lock().expect("nothing panics here");
        known.retain(|_, visitor| now.duration_since(visitor.seen) < VISIT);
        let visitor = known.entry(id.clone()).or_insert_with(|| Visitor {
            token: storage::random_id(),
            seen: now,
            started: now,
            sent: Vec::new(),
        });
        visitor.seen = now;
        visitor.token.clone()
    }

    /// Checks a request in the order of ELMO and counts it if it is allowed.
    pub fn allow(
        &self,
        id: &SessionId,
        action: Action,
        token: &str,
        honeypot: &str,
    ) -> Result<(), Refusal> {
        self.check(id, action, token, honeypot)
            .inspect_err(|refusal| tracing::warn!(?action, ?refusal, "refused a request"))
    }

    fn check(
        &self,
        id: &SessionId,
        action: Action,
        token: &str,
        honeypot: &str,
    ) -> Result<(), Refusal> {
        let now = Instant::now();
        let (allowed, needed) = match action {
            Action::Submit => (self.limits.submissions, self.limits.time_for_submission),
            Action::Feedback => (self.limits.feedbacks, self.limits.time_for_feedback),
        };
        if !honeypot.trim().is_empty() {
            return Err(Refusal::Honeypot);
        }
        let mut known = self.known.lock().expect("nothing panics here");
        let visitor = known
            .get_mut(id)
            .filter(|visitor| is_equal(&visitor.token, token))
            .ok_or(Refusal::Token)?;
        visitor
            .sent
            .retain(|(_, time)| now.duration_since(*time) < self.limits.window);
        let sent = visitor.sent.iter().filter(|(sent, _)| *sent == action);
        if sent.count() >= allowed {
            return Err(Refusal::TooMany);
        }
        if now.duration_since(visitor.started) < needed {
            return Err(Refusal::TooFast);
        }
        visitor.sent.push((action, now));
        visitor.started = now;
        Ok(())
    }
}

/// Takes equally long wherever the texts differ, so nobody can guess a secret step by step.
pub fn is_equal(one: &str, other: &str) -> bool {
    one.len() == other.len()
        && one
            .bytes()
            .zip(other.bytes())
            .fold(0, |difference, (one, other)| difference | (one ^ other))
            == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn visitors(time_for_feedback: Duration) -> Visitors {
        Visitors::new(Limits {
            feedbacks: 2,
            time_for_feedback,
            time_for_submission: Duration::ZERO,
            ..Limits::default()
        })
    }

    #[test]
    fn only_the_own_token_opens_the_door() {
        let visitors = visitors(Duration::ZERO);
        let (one, two) = (SessionId::new(), SessionId::new());
        let token = visitors.token(&one);
        let submit = |id, token: &str| visitors.allow(id, Action::Submit, token, "");
        assert_eq!(submit(&one, &token), Ok(()));
        assert_eq!(submit(&one, ""), Err(Refusal::Token));
        assert_eq!(submit(&two, &token), Err(Refusal::Token));
        visitors.token(&two);
        assert_eq!(submit(&two, &token), Err(Refusal::Token));
        assert_eq!(
            visitors.allow(&one, Action::Submit, &token, "http://spam.example"),
            Err(Refusal::Honeypot)
        );
        // A second tab does not spoil the first one.
        assert_eq!(visitors.token(&one), token);
    }

    #[test]
    fn every_action_has_its_own_limit() {
        let visitors = visitors(Duration::ZERO);
        let id = SessionId::new();
        let token = visitors.token(&id);
        let send = |action| visitors.allow(&id, action, &token, "");
        assert_eq!(send(Action::Feedback), Ok(()));
        assert_eq!(send(Action::Feedback), Ok(()));
        assert_eq!(send(Action::Feedback), Err(Refusal::TooMany));
        assert_eq!(send(Action::Submit), Ok(()));
    }

    #[test]
    fn nobody_fills_in_a_form_in_no_time() {
        let visitors = visitors(Duration::from_secs(60));
        let id = SessionId::new();
        let token = visitors.token(&id);
        assert_eq!(
            visitors.allow(&id, Action::Feedback, &token, ""),
            Err(Refusal::TooFast)
        );
    }

    #[test]
    fn foreign_cookies_are_not_used() {
        let id = SessionId::new();
        let find = |cookies: &str| {
            let mut headers = HeaderMap::new();
            headers.insert(header::COOKIE, cookies.parse().unwrap());
            cookie(&headers)
        };
        let cookies = format!("a=b; {COOKIE}={}; c=d", id.as_str());
        assert!(find(&cookies) == Some(id));
        assert!(find(&format!("{COOKIE}=../../etc")).is_none());
        assert!(find("a=b").is_none());
    }
}
