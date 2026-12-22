//! What a browser saves on its own while somebody fills in the form.

use std::fs;
use std::io;
use std::path::PathBuf;
use std::time::Duration;

use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::session::SessionId;
use crate::storage;

/// The file format of ELMO.
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Draft {
    pub id: String,
    session_id: String,
    pub updated_at: String,
    pub payload: Value,
    pub checksum: String,
}

pub struct Drafts {
    directory: PathBuf,
    /// `None` keeps drafts forever.
    max_age: Option<Duration>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Missing {
    /// The draft belongs to another browser.
    Foreign,
    Unknown,
}

impl Drafts {
    pub fn new(directory: PathBuf, max_age: Option<Duration>) -> Self {
        Self { directory, max_age }
    }

    /// Saves a draft under a new number.
    pub fn create(&self, owner: &SessionId, payload: Value) -> io::Result<Draft> {
        self.save(owner, storage::random_id(), payload)
    }

    /// Saves a draft and tells whether it is new for this browser. A number that is no
    /// longer known, or that another browser uses, becomes a draft of its own.
    pub fn update(&self, owner: &SessionId, id: &str, payload: Value) -> io::Result<(Draft, bool)> {
        let is_new = !self.path(owner, id).is_file();
        let draft = self.save(owner, id.to_owned(), payload)?;
        Ok((draft, is_new))
    }

    pub fn get(&self, owner: &SessionId, id: &str) -> Result<Draft, Missing> {
        read(&self.path(owner, id)).ok_or_else(|| {
            let is_foreign = storage::entries(&self.directory)
                .iter()
                .any(|directory| directory.join(format!("{id}.json")).is_file());
            if is_foreign {
                Missing::Foreign
            } else {
                Missing::Unknown
            }
        })
    }

    /// The draft that this browser saved last.
    pub fn latest(&self, owner: &SessionId) -> Option<Draft> {
        storage::entries(&self.directory.join(owner.as_str()))
            .iter()
            .filter_map(read)
            .max_by(|one, two| (&one.updated_at, &one.id).cmp(&(&two.updated_at, &two.id)))
    }

    pub fn delete(&self, owner: &SessionId, id: &str) -> io::Result<()> {
        fs::remove_file(self.path(owner, id))
    }

    pub fn remove_old(&self) {
        if let Some(max_age) = self.max_age {
            storage::remove_older_than(&self.directory, max_age);
        }
    }

    fn save(&self, owner: &SessionId, id: String, payload: Value) -> io::Result<Draft> {
        let checksum = Sha256::digest(serde_json::to_vec(&payload)?);
        let draft = Draft {
            session_id: owner.as_str().to_owned(),
            updated_at: Timestamp::now()
                .strftime("%Y-%m-%dT%H:%M:%S.%6fZ")
                .to_string(),
            checksum: storage::hex(&checksum),
            payload,
            id,
        };
        storage::write_json(&self.path(owner, &draft.id), &draft)?;
        Ok(draft)
    }

    /// Both numbers were checked, so they cannot lead out of the directory.
    fn path(&self, owner: &SessionId, id: &str) -> PathBuf {
        debug_assert!(storage::is_id(id));
        self.directory
            .join(owner.as_str())
            .join(format!("{id}.json"))
    }
}

fn read(path: &PathBuf) -> Option<Draft> {
    serde_json::from_slice(&fs::read(path).ok()?).ok()
}
