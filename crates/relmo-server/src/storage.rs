//! Files that outlive a restart. They replace ELMO's database.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use serde::Serialize;

/// Creates the directory and makes sure that files can be written there. Otherwise only
/// the first submission would show that a volume has the wrong owner.
pub fn prepare(directory: &Path) -> Result<(), String> {
    let probe = directory.join(format!("probe-{}", random_id()));
    write(&probe, b"")
        .and_then(|()| fs::remove_file(&probe))
        .map_err(|error| format!("cannot write to {}: {error}", directory.display()))
}

/// Writes the file completely or not at all, so readers never see half of it.
pub fn write(path: &Path, content: &[u8]) -> io::Result<()> {
    if let Some(directory) = path.parent() {
        fs::create_dir_all(directory)?;
    }
    let temporary = path.with_extension(format!("tmp-{}", random_id()));
    fs::write(&temporary, content)
        .and_then(|()| fs::rename(&temporary, path))
        .inspect_err(|_| {
            // The error of the write matters, not the one of the clean-up.
            let _ = fs::remove_file(&temporary);
        })
}

pub fn write_json(path: &Path, content: &impl Serialize) -> io::Result<()> {
    write(path, &serde_json::to_vec_pretty(content)?)
}

/// 32 hexadecimal digits that nobody can guess.
pub fn random_id() -> String {
    let mut bytes = [0; 16];
    getrandom::fill(&mut bytes).expect("the system has random numbers");
    hex(&bytes)
}

/// Whether `random_id` could have made this.
pub fn is_id(value: &str) -> bool {
    value.len() == 32
        && value
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Deletes files that nobody has changed for this long, and the directories that they
/// leave empty. Looks into `directory` and one level below.
pub fn remove_older_than(directory: &Path, age: Duration) {
    let Some(limit) = SystemTime::now().checked_sub(age) else {
        return;
    };
    for path in entries(directory) {
        if path.is_dir() {
            entries(&path)
                .iter()
                .for_each(|path| remove_if_old(path, limit));
            // Fails if there are files left, which is what we want.
            let _ = fs::remove_dir(&path);
        } else {
            remove_if_old(&path, limit);
        }
    }
}

fn remove_if_old(path: &Path, limit: SystemTime) {
    let changed = fs::metadata(path).and_then(|data| data.modified());
    if changed.is_ok_and(|changed| changed < limit)
        && let Err(error) = fs::remove_file(path)
    {
        tracing::warn!("cannot delete {}: {error}", path.display());
    }
}

/// When the file was changed. `None` if there is no such file.
pub fn modified(path: &Path) -> Option<SystemTime> {
    fs::metadata(path).and_then(|data| data.modified()).ok()
}

pub fn entries(directory: &Path) -> Vec<PathBuf> {
    fs::read_dir(directory)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_files_disappear_and_new_ones_stay() {
        let root = std::env::temp_dir().join(format!("relmo-storage-{}", random_id()));
        write(&root.join("a/old.json"), b"{}").unwrap();
        write(&root.join("b/new.json"), b"{}").unwrap();
        write(&root.join("old.json"), b"{}").unwrap();
        let long_ago = SystemTime::now() - Duration::from_secs(1000);
        for name in ["a/old.json", "old.json"] {
            let file = fs::File::options()
                .write(true)
                .open(root.join(name))
                .unwrap();
            file.set_modified(long_ago).unwrap();
        }
        remove_older_than(&root, Duration::from_secs(500));
        assert!(!root.join("a").exists());
        assert!(!root.join("old.json").exists());
        assert!(root.join("b/new.json").exists());
        fs::remove_dir_all(root).unwrap();
    }
}
