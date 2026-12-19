use backstage_core::{
    error::{Code, Error, Result},
    protocol::JOBS_STOPPED,
};
use std::{
    fs::{self, OpenOptions},
    io::ErrorKind,
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard, PoisonError},
};

pub(super) struct PersonStop {
    marker: PathBuf,
    held: Mutex<bool>,
}

impl PersonStop {
    pub(super) fn open(daemon: &Path) -> Self {
        let marker = daemon.join(JOBS_STOPPED);
        Self {
            held: Mutex::new(marker.try_exists().unwrap_or(true)),
            marker,
        }
    }

    fn state(&self) -> MutexGuard<'_, bool> {
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn held(&self) -> bool {
        *self.state()
    }

    pub(super) fn hold(&self) -> bool {
        let mut held = self.state();
        *held = true;
        OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(false)
            .mode(0o600)
            .custom_flags(libc::O_NOFOLLOW)
            .open(&self.marker)
            .is_ok()
    }

    pub(super) fn clear(&self) -> Result<()> {
        let mut held = self.state();
        match fs::remove_file(&self.marker) {
            Err(error) if error.kind() != ErrorKind::NotFound => Err(Error::new(
                Code::Stopped,
                "Background jobs stay stopped: the helper could not clear the Stop",
            )
            .with_source(error)),
            _ => {
                *held = false;
                Ok(())
            }
        }
    }
}
