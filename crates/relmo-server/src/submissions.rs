//! Submitted datasets. ELMO kept them in its database forever, RELMO for 30 days, in
//! case a mail gets lost.

use std::fs;
use std::io;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;

use relmo_core::dataset::Dataset;
use serde::{Deserialize, Serialize};

use crate::storage;

pub const MAX_AGE: Duration = Duration::from_secs(30 * 24 * 60 * 60);

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Stored {
    pub id: u64,
    /// Local time with its distance to UTC.
    pub submitted_at: String,
    /// The day of the submission as `YYYY-MM-DD`.
    pub day: String,
    /// In how many weeks the researchers need the publication.
    pub weeks: Option<u8>,
    pub data_url: String,
    pub dataset: Dataset,
}

/// A file in which the researchers describe their data.
pub struct Description {
    pub extension: &'static str,
    pub content_type: &'static str,
    pub content: Vec<u8>,
}

pub struct Submissions {
    directory: PathBuf,
    /// Holds the last number, so that numbers are not used again after 30 days.
    counter: PathBuf,
    /// Nobody else gives out a number while this is locked.
    counting: Mutex<()>,
}

impl Submissions {
    pub fn new(directory: PathBuf) -> Self {
        Self {
            counter: directory.with_file_name("last-submission"),
            directory,
            counting: Mutex::new(()),
        }
    }

    /// Gives the submission the next number and saves it.
    pub fn add(
        &self,
        mut submission: Stored,
        description: Option<&Description>,
    ) -> io::Result<Stored> {
        let _guard = self.counting.lock().expect("nothing panics here");
        let counted = fs::read_to_string(&self.counter)
            .ok()
            .and_then(|number| number.trim().parse::<u64>().ok());
        let found = storage::entries(&self.directory)
            .iter()
            .filter_map(|path| path.file_stem()?.to_str()?.parse().ok())
            .max();
        submission.id = counted.max(found).unwrap_or_default() + 1;
        let path = self.path(submission.id);
        if let Some(description) = description {
            storage::write(
                &path.with_extension(description.extension),
                &description.content,
            )?;
        }
        storage::write_json(&path, &submission)?;
        storage::write(&self.counter, submission.id.to_string().as_bytes())?;
        Ok(submission)
    }

    pub fn get(&self, id: u64) -> Option<Stored> {
        serde_json::from_slice(&fs::read(self.path(id)).ok()?).ok()
    }

    pub fn remove_old(&self) {
        storage::remove_older_than(&self.directory, MAX_AGE);
    }

    fn path(&self, id: u64) -> PathBuf {
        self.directory.join(format!("{id}.json"))
    }
}

#[cfg(test)]
mod tests {
    use std::time::SystemTime;

    use super::*;

    #[test]
    fn numbers_are_never_used_twice() {
        let root = std::env::temp_dir().join(format!("relmo-{}", storage::random_id()));
        let directory = root.join("submissions");
        let submissions = Submissions::new(directory.clone());
        let submission = Stored {
            id: 0,
            submitted_at: "2026-12-22T10:00:00+01:00".to_owned(),
            day: "2026-12-22".to_owned(),
            weeks: Some(2),
            data_url: String::new(),
            dataset: Dataset::default(),
        };
        assert_eq!(submissions.add(submission.clone(), None).unwrap().id, 1);
        assert_eq!(submissions.add(submission.clone(), None).unwrap().id, 2);

        let long_ago = SystemTime::now() - MAX_AGE * 2;
        for path in storage::entries(&directory) {
            let file = fs::File::options().write(true).open(path).unwrap();
            file.set_modified(long_ago).unwrap();
        }
        submissions.remove_old();
        assert!(submissions.get(2).is_none());
        // The same after a restart.
        let submissions = Submissions::new(directory.clone());
        assert_eq!(submissions.add(submission, None).unwrap().id, 3);
        assert_eq!(submissions.get(3).unwrap().weeks, Some(2));
        fs::remove_dir_all(root).unwrap();
    }
}
