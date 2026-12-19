//! The person's Stop as one state, kept in one file beside the controller
//! lock. Every state but [`Stop::Running`] refuses agents.
use super::Controller;
use backstage_core::{
    error::{Code, Error, Result},
    files::{Durability, Lock, LockFile, lock_within, open_lock, read_own, write_private_with},
};
use std::{fs, io::ErrorKind, time::Duration};

const LIMIT: u64 = 64;
const PATIENCE: Duration = Duration::from_millis(500);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stop {
    Running,
    /// Agents are refused here; the helper has not confirmed it yet.
    Stopping,
    Stopped,
    /// The person resumed; agents stay refused until the helper confirms it.
    Resuming,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StopEvent {
    Stop,
    HelperStopped,
    Resume,
    HelperResumed,
    ResumeFailed,
}

impl Stop {
    #[must_use]
    pub fn after(self, event: StopEvent) -> Self {
        match (self, event) {
            (_, StopEvent::Stop) | (Self::Resuming, StopEvent::ResumeFailed) => Self::Stopping,
            (Self::Stopping, StopEvent::HelperStopped) => Self::Stopped,
            (Self::Stopping | Self::Stopped, StopEvent::Resume) => Self::Resuming,
            (Self::Resuming, StopEvent::HelperResumed) => Self::Running,
            (state, _) => state,
        }
    }

    pub fn holds(self) -> bool {
        self != Self::Running
    }

    fn name(self) -> &'static str {
        match self {
            Self::Running => "running",
            Self::Stopping => "stopping",
            Self::Stopped => "stopped",
            Self::Resuming => "resuming",
        }
    }

    fn named(name: &[u8]) -> Self {
        [Self::Stopped, Self::Resuming]
            .into_iter()
            .find(|state| state.name().as_bytes() == name)
            .unwrap_or(Self::Stopping)
    }
}

impl Controller {
    /// A note that is there but says nothing known, as one a full disk cut
    /// short, is a Stop the helper still has to hear of.
    pub fn stop_state(&self) -> Stop {
        if !self.stop_noted() {
            return Stop::Running;
        }
        read_own(&self.stopped, LIMIT).map_or(Stop::Stopping, |name| Stop::named(&name))
    }

    /// # Errors
    ///
    /// Returns the failure to save the new state. A Stop is noted as long
    /// as its file can be made at all, whatever else fails.
    pub fn advance_stop(&self, event: StopEvent) -> Result<Stop> {
        self.refuse_linked_directory()?;
        self.make_directory()?;
        let _lock = match self.lock_stop() {
            Err(error) if event != StopEvent::Stop => return Err(error),
            lock => lock.ok(),
        };

        let before = self.stop_state();
        let after = before.after(event);
        if after != before {
            self.save_stop(after)?;
        }
        Ok(after)
    }

    fn lock_stop(&self) -> Result<LockFile> {
        let lock = open_lock(&self.stopped.with_extension("stop.lock"))?;
        lock_within(&lock, Lock::Exclusive, PATIENCE).map_err(|_| {
            Error::new(
                Code::Busy,
                "Another Stop or Resume is being saved. Try again.",
            )
        })?;
        Ok(lock)
    }

    fn save_stop(&self, state: Stop) -> Result<()> {
        if !state.holds() {
            return self.remove_stop();
        }
        match write_private_with(&self.stopped, state.name().as_bytes(), Durability::Disk) {
            Err(_)
                if state != Stop::Resuming
                    && matches!(self.stop_state(), Stop::Stopping | Stop::Stopped) =>
            {
                Ok(())
            }
            written => written,
        }
    }

    /// # Errors
    ///
    /// Returns the failure to remove the Stop's file.
    pub fn forget_stop(&self) -> Result<()> {
        self.refuse_linked_directory()?;
        let _lock = self.lock_stop()?;
        self.remove_stop()
    }

    fn remove_stop(&self) -> Result<()> {
        match fs::remove_file(&self.stopped) {
            Err(error) if error.kind() != ErrorKind::NotFound => {
                Err(Error::writing(&self.stopped, error))
            }
            _ => Ok(()),
        }
    }
}

#[cfg(test)]
#[path = "stop_tests.rs"]
mod tests;
