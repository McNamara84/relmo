//! The DOI of a dataset that was published before, and its next version.

use dioxus::prelude::*;
use relmo_core::config::Variant;
use relmo_core::validation::{Mistake, next_version};

use crate::api;
use crate::form::Form;

/// What follows from the DOI of the submission.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum DoiState {
    /// There is no DOI, so the dataset gets a new one.
    #[default]
    New,
    Checking,
    /// Key of the text that says why this DOI cannot be used.
    Blocked(&'static str),
    /// The dataset is public. Its next version has this number.
    Published {
        next: String,
    },
}

/// Asks DataCite about the DOI in the form.
pub async fn check(form: Form) -> DoiState {
    let mut state = form.doi_state;
    let doi = form.general.peek().doi.trim().to_owned();
    // The field itself says what is wrong with the format. Models of the gravity field
    // may have any DOI, also one that is only reserved.
    if doi.is_empty() || has_wrong_format(form) || form.variant == Variant::Gem {
        state.set(DoiState::New);
        return DoiState::New;
    }
    state.set(DoiState::Checking);
    let result = match api::doi_record(&doi).await {
        Err(_) => DoiState::Blocked("resourceInfo.doiLookupBlocked"),
        Ok(None) => DoiState::Blocked("resourceInfo.doiNotFoundBlocked"),
        Ok(Some(record)) => {
            let version = record["version"].as_str().unwrap_or_default();
            match next_version(version) {
                Some(next) => DoiState::Published { next },
                None => DoiState::Blocked("resourceInfo.doiVersionBlocked"),
            }
        }
    };
    // Somebody may have typed another DOI while DataCite was thinking.
    if form.general.peek().doi.trim() == doi {
        state.set(result.clone());
    }
    result
}

/// Checks a DOI that was just entered and fills in the version that belongs to it.
pub async fn check_and_fill(mut form: Form) {
    if let DoiState::Published { next } = check(form).await {
        form.general.write().version = next;
    }
}

/// The version that a published dataset gets next, if the form has another one.
pub fn wrong_version(form: Form) -> Option<String> {
    let state = form.doi_state;
    let DoiState::Published { next } = &*state.read() else {
        return None;
    };
    (form.general.read().version.trim() != next).then(|| next.clone())
}

pub fn has_wrong_format(form: Form) -> bool {
    let mistakes = form.mistakes_in(&form.general.peek());
    let is_wrong = |mistake| matches!(mistake, Mistake::Doi | Mistake::DoiPrefix);
    mistakes.into_iter().any(is_wrong)
}
