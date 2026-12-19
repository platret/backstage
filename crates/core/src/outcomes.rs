//! What a helper service remembers of the changes it was asked for: each
//! one that named itself, while it is carried out and, once it ends, the
//! reply it came to. A reply lost on its way is then not an outcome nobody
//! knows: whoever asked may ask what became of the change, and one asked
//! for again is never carried out again. Only the most recent are kept, in
//! memory and, where the service has a folder for them, on disk, so that the
//! next service remembers them too.
use crate::{
    error::Result,
    files::{Durability, Token},
    record_folder::{RecordFolder, Records},
    transport::final_row,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{HashMap, VecDeque},
    path::Path,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::Duration,
};

/// The capability to remember what changes came to, as a service's hello
/// lists it.
pub const OUTCOMES: &str = "outcomes-v1";

/// The most ended changes a service remembers; the oldest is forgotten
/// first.
const KEPT: usize = 256;

/// The longest reply remembered, as JSON text. What a change that ends with
/// a longer one came to is unknown.
const REPLY_MAX: usize = 64 * 1024;

static CHANGES: Records = Records {
    folder: "changes",
    noun: "change",
    lock_wait: Duration::from_secs(2),
    durability: Durability::Kernel,
    bytes: REPLY_MAX as u64 + 1024,
};

/// What a service knows of one change.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "lowercase")]
pub enum Outcome {
    /// Never asked of this service, forgotten since, or ended without a
    /// reply to remember.
    Unknown,
    /// Asked, and still being carried out.
    Running,
    /// Ended, with this final reply.
    Done { reply: Value },
}

impl Outcome {
    /// The reply to a request for this outcome.
    pub fn answer(&self) -> Value {
        let mut answer = json!(self);
        answer["ok"] = json!(true);
        answer
    }

    /// The final reply a service's `answer` to an outcome request holds:
    /// only that of a change that ended, shaped as a final reply is.
    /// Anything else leaves what the change came to unknown.
    pub fn remembered(answer: &Value) -> Option<Value> {
        if answer["ok"] != true {
            return None;
        }
        match Self::deserialize(answer).ok()? {
            Self::Done { reply }
                if reply
                    .as_object()
                    .is_some_and(|row| matches!(final_row(row), Ok(true))) =>
            {
                Some(reply)
            }
            Self::Done { .. } | Self::Running | Self::Unknown => None,
        }
    }
}

/// The changes one service remembers.
#[derive(Default)]
pub struct Outcomes {
    changes: Mutex<Changes>,
    folder: Option<RecordFolder<Token>>,
}

#[derive(Default)]
struct Changes {
    /// Every remembered change.
    known: HashMap<Token, Outcome>,
    /// Those that ended, oldest first.
    ended: VecDeque<Token>,
}

impl Outcomes {
    /// The changes remembered in `service`'s folder as well as in memory.
    /// One the last service had begun and not ended has an unknown outcome.
    ///
    /// # Errors
    ///
    /// Returns the failure to make the folder or to read it completely.
    pub fn kept_in(service: &Path) -> Result<Self> {
        let folder = RecordFolder::at(service, &CHANGES);
        folder.make()?;
        folder.sweep(|_| false);
        let mut found = folder.newest_complete(|change: &Token, bytes| {
            let ended = serde_json::from_slice(bytes)
                .ok()
                .filter(|outcome| matches!(outcome, Outcome::Done { .. }));
            Some((change.clone(), ended.unwrap_or(Outcome::Unknown)))
        })?;
        found.reverse();
        let outcomes = Self {
            changes: Mutex::default(),
            folder: Some(folder),
        };
        for (change, outcome) in found {
            outcomes.end(&mut outcomes.changes(), change, outcome);
        }
        Ok(outcomes)
    }

    /// Start remembering `change`. None when it is remembered already,
    /// under way or ended: a change asked for twice is carried out once.
    pub fn begin(self: &Arc<Self>, change: Token) -> Option<Remembering> {
        let mut changes = self.changes();
        if changes.known.contains_key(&change) {
            return None;
        }
        self.save(&change, &Outcome::Running);
        changes.known.insert(change.clone(), Outcome::Running);
        Some(Remembering {
            outcomes: self.clone(),
            change: Some(change),
        })
    }

    /// What this service knows of `change`.
    pub fn of(&self, change: &Token) -> Outcome {
        self.changes()
            .known
            .get(change)
            .cloned()
            .unwrap_or(Outcome::Unknown)
    }

    fn save(&self, change: &Token, outcome: &Outcome) {
        if let Some(folder) = &self.folder {
            let _ = folder.write_json(change, outcome);
        }
    }

    fn end(&self, changes: &mut Changes, change: Token, outcome: Outcome) {
        changes.known.insert(change.clone(), outcome);
        changes.ended.push_back(change);
        while changes.ended.len() > KEPT
            && let Some(oldest) = changes.ended.pop_front()
        {
            changes.known.remove(&oldest);
            if let Some(folder) = &self.folder {
                folder.remove(&oldest);
            }
        }
    }

    /// The memory is plain data, whole after every change to it, so one a
    /// panicking holder left is still read.
    fn changes(&self) -> MutexGuard<'_, Changes> {
        self.changes.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// A remembered change being carried out. Dropped without its reply, its
/// outcome is unknown: the service itself cannot say what it came to.
#[must_use = "dropping it at once leaves the change's outcome unknown"]
pub struct Remembering {
    outcomes: Arc<Outcomes>,
    /// The change, until its reply is remembered.
    change: Option<Token>,
}

impl Remembering {
    /// Remember `reply` as what the change came to: should the reply be
    /// lost on its way, it can still be asked for. False says it is too long
    /// to be remembered.
    pub fn done(mut self, reply: &Value) -> bool {
        let Some(change) = self.change.take() else {
            return false;
        };
        let fits = serde_json::to_string(reply).is_ok_and(|text| text.len() <= REPLY_MAX);
        let outcome = if fits {
            Outcome::Done {
                reply: reply.clone(),
            }
        } else {
            Outcome::Unknown
        };
        let mut changes = self.outcomes.changes();
        self.outcomes.save(&change, &outcome);
        self.outcomes.end(&mut changes, change, outcome);
        fits
    }
}

impl Drop for Remembering {
    fn drop(&mut self) {
        if let Some(change) = self.change.take() {
            let mut changes = self.outcomes.changes();
            self.outcomes.end(&mut changes, change, Outcome::Unknown);
        }
    }
}

#[cfg(test)]
#[path = "outcomes_tests.rs"]
mod tests;
