// ═══════════════════════════════════════════════════════════════════════
//  bazus · store / home
//  Where Bazus keeps its things, and how it avoids recording twice.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════

use std::{
    env,
    fs::{self, File},
    io,
    path::{Path, PathBuf},
};

/// One folder per person: `%LOCALAPPDATA%\Bazus`. Other people who use the
/// same PC cannot read it, and it does not follow anybody to another PC.
#[derive(Debug, Clone)]
pub struct Home(PathBuf);

impl Home {
    pub fn find() -> io::Result<Self> {
        if let Some(chosen) = env::var_os("BAZUS_HOME") {
            return Self::at(Path::new(&chosen));
        }
        let base = env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .or_else(|| env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/share")))
            .ok_or_else(|| io::Error::other("no home folder was found"))?;
        Self::at(&base.join("Bazus"))
    }

    pub fn at(folder: &Path) -> io::Result<Self> {
        fs::create_dir_all(folder)?;
        Ok(Home(folder.into()))
    }

    pub fn database(&self) -> PathBuf {
        self.0.join("history.db")
    }

    pub fn office(&self) -> PathBuf {
        self.0.join("office.json")
    }

    /// Certificates and the sign-in list, when this PC serves an office.
    pub fn office_server(&self) -> PathBuf {
        self.0.join("office-server")
    }

    /// Remembers that the setup window was finished.
    pub fn setup(&self) -> PathBuf {
        self.0.join("setup.json")
    }

    pub fn ai_settings(&self) -> PathBuf {
        self.0.join("ai.json")
    }

    /// Claims the right to record. `None` means somebody else already does.
    ///
    /// The desktop app and `bazus record` both call this, so running the two
    /// together is harmless. The system releases the lock when the process
    /// ends, however it ends, so there is no stale lock to clean up.
    pub fn claim(&self) -> io::Result<Option<File>> {
        let file = File::create(self.0.join("recording.lock"))?;
        match file.try_lock() {
            Ok(()) => Ok(Some(file)),
            Err(fs::TryLockError::WouldBlock) => Ok(None),
            Err(fs::TryLockError::Error(error)) => Err(error),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_one_may_record() {
        let folder = tempfile::tempdir().unwrap();
        let home = Home::at(folder.path()).unwrap();
        let first = home.claim().unwrap();
        assert!(first.is_some());
        assert!(home.claim().unwrap().is_none());
        drop(first);
        assert!(home.claim().unwrap().is_some());
    }
}
