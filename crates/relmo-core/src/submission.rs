//! What the form and the server tell each other when somebody submits a dataset or
//! sends feedback.

use serde::{Deserialize, Serialize};

use crate::dataset::Dataset;
use crate::export;
use crate::validation::Issue;

/// The largest file with a description of the data, in bytes.
pub const LARGEST_DESCRIPTION: usize = 10 * 1024 * 1024;

/// How many questions the feedback form has.
pub const FEEDBACK_QUESTIONS: usize = 7;

/// What the form gets when it opens.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Start {
    /// Proves that a later request comes from this form.
    pub token: String,
    /// For the files that the browser writes itself.
    pub export: export::Context,
}

/// Belongs to every request that sends mail.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Proof {
    pub token: String,
    /// A field that people cannot see. Bots fill it in.
    pub trap: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Submission {
    pub proof: Proof,
    pub dataset: Dataset,
    /// In how many weeks the publication is needed: 2, 4 or 6.
    pub weeks: Option<u8>,
    /// Where the curators find the data.
    pub data_url: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Feedback {
    pub proof: Proof,
    pub answers: [String; FEEDBACK_QUESTIONS],
}

/// Something that is counted without saying who did it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Event {
    pub kind: EventKind,
    /// What happened, for example the error.
    #[serde(default)]
    pub status: String,
    /// How long the form was open.
    #[serde(default)]
    pub seconds: Option<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum EventKind {
    PageLoaded,
    Save,
    Submit,
}

/// The submission has reached the curators.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Accepted {
    pub id: u64,
    /// The server only pretended to send mail.
    pub simulated: bool,
    /// Contacts who did not get a confirmation.
    pub unconfirmed: Vec<String>,
}

/// The server did not do what the form asked for.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Refused {
    pub reason: Reason,
    /// The reason in English, for everybody who does not use the form.
    pub message: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub issues: Vec<Issue>,
}

/// The form shows a text in the language of the user for each of them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum Reason {
    /// The request is not what the form sends.
    Request,
    /// The form was opened too long ago, or another page sent the request.
    Token,
    TooManyRequests,
    TooFast,
    /// Fields are missing or wrong.
    Dataset,
    /// DataCite does not know the DOI.
    UnknownDoi,
    /// Nobody can say whether the DOI exists.
    UncheckedDoi,
    /// The version at DataCite does not have the form `major.minor`.
    UnclearVersion,
    #[serde(rename_all = "camelCase")]
    WrongVersion {
        expected: String,
    },
    LicenseNotAllowed,
    /// Nobody can say which licenses are allowed.
    LicensesUnavailable,
    DataUrl,
    DescriptionType,
    DescriptionSize,
    /// The file has no content.
    DescriptionEmpty,
    /// The server could not keep the submission.
    NotSaved,
    /// The submission is saved, but the curators do not know about it.
    #[serde(rename_all = "camelCase")]
    MailFailed {
        id: Option<u64>,
        contact: String,
    },
}
