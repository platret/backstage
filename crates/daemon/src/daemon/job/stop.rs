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
use tokio::sync::watch;

pub(super) struct PersonStop {
    marker: PathBuf,
    saving: Mutex<()>,
    held: watch::Sender<bool>,
}

impl PersonStop {
    pub(super) fn open(daemon: &Path) -> Self {
        let marker = daemon.join(JOBS_STOPPED);
        Self {
            saving: Mutex::new(()),
            held: watch::Sender::new(marker.try_exists().unwrap_or(true)),
            marker,
        }
    }

    fn saving(&self) -> MutexGuard<'_, ()> {
        self.saving.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn held(&self) -> bool {
        *self.held.borrow()
    }

    pub(super) fn heard(&self) -> watch::Receiver<bool> {
        self.held.subscribe()
    }

    fn set(&self, held: bool) {
        self.held
            .send_if_modified(|now| std::mem::replace(now, held) != held);
    }

    pub(super) fn hold(&self) -> bool {
        let _saving = self.saving();
        self.set(true);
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
        let _saving = self.saving();
        match fs::remove_file(&self.marker) {
            Err(error) if error.kind() != ErrorKind::NotFound => Err(Error::new(
                Code::Stopped,
                "Background jobs stay stopped: the helper could not clear the Stop",
            )
            .with_source(error)),
            _ => {
                self.set(false);
                Ok(())
            }
        }
    }
}
