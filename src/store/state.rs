//! The cat's settings & the last treat & pet, shared by all windows.

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::fs::{self, File, OpenOptions};
use std::io::ErrorKind;
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

/// Missing fields keep their defaults when an older file is read.
#[derive(Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default)]
pub struct State {
    /// The command to add in new shells.
    pub name: Option<String>,
    /// Whether the cat should stay still.
    pub quiet: bool,
    /// Times in microseconds since the Unix epoch. Zero means never.
    pub last_treat: u64,
    /// When the cat was last petted.
    pub last_pet: u64,
}

/// Reads a complete copy. No file yet means no commands yet.
pub fn read(folder: &Path) -> Result<State> {
    match File::open(folder.join("state.json")) {
        Ok(file) => serde_json::from_reader(file).context("could not read state.json"),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(State::default()),
        Err(error) => Err(error.into()),
    }
}

/// Keeps two commands from losing each other's changes. The lock has its own file
/// because each write replaces state.json.
pub fn update(folder: &Path, change: impl FnOnce(&mut State)) -> Result<()> {
    fs::create_dir_all(folder)?;
    let lock = OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .mode(0o600)
        .open(folder.join("state.lock"))?;
    lock.lock()?;
    let mut state = read(folder)?;
    change(&mut state);
    let mut next = tempfile::NamedTempFile::new_in(folder)?;
    serde_json::to_writer(&mut next, &state)?;
    next.as_file().sync_all()?;
    next.persist(folder.join("state.json"))?;
    Ok(())
}

/// Gives a new treat or pet a fresh time even if the clock went back.
pub fn stamp(last: &mut u64) {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    *last = last
        .saturating_add(1)
        .max(u64::try_from(now.as_micros()).unwrap_or(u64::MAX));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_windows_keep_both_changes() -> Result<()> {
        let folder = tempfile::tempdir()?;
        let path = folder.path();
        assert_eq!(read(path)?, State::default());
        std::thread::scope(|scope| -> Result<()> {
            let other = scope.spawn(|| update(path, |state| state.quiet = true));
            update(path, |state| stamp(&mut state.last_pet))?;
            other
                .join()
                .map_err(|_| anyhow::anyhow!("window panicked"))?
        })?;
        let state = read(path)?;
        assert!(state.quiet && state.last_pet > 0);
        Ok(())
    }

    #[test]
    fn a_broken_file_is_left_alone() -> Result<()> {
        let folder = tempfile::tempdir()?;
        let file = folder.path().join("state.json");
        fs::write(&file, "{")?;
        assert!(update(folder.path(), |state| state.quiet = true).is_err());
        assert_eq!(fs::read_to_string(file)?, "{");
        Ok(())
    }
}
