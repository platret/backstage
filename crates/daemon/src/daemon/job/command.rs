use super::{
    observe::{Kernel, Live, observe},
    record::{Record, Stopping, VERSION},
    store::{Found, Store},
};
use backstage_core::{
    error::{Code, Error, Result},
    protocol::{How, JOB_GRACE, JobId, JobState},
    time::{ms, now_ms},
};
use std::{
    path::Path,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::Duration,
};

pub(in crate::daemon) struct Commands(Option<Kept>);

struct Kept {
    store: Mutex<Store>,
    uid: u32,
    boot: String,
}

pub(in crate::daemon) struct Noted(Option<Box<Record>>);

impl Kept {
    fn store(&self) -> MutexGuard<'_, Store> {
        self.store.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn unrecorded(error: Error) -> Error {
    Error::new(
        Code::SpawnFailed,
        format!("The command could not be recorded: {}", error.error),
    )
    .with_source(error)
}

impl Commands {
    pub(in crate::daemon) fn detached() -> Self {
        Self(None)
    }

    pub(super) fn open(daemon: &Path, uid: u32, boot: String) -> Result<Self> {
        Ok(Self(Some(Kept {
            store: Mutex::new(Store::commands(daemon)?),
            uid,
            boot,
        })))
    }

    pub(in crate::daemon) async fn announce(
        self: &Arc<Self>,
        program: &Path,
        timeout: Duration,
    ) -> Result<Noted> {
        let Some(kept) = &self.0 else {
            return Ok(Noted(None));
        };
        let now = now_ms();
        let record = Box::new(Record {
            version: VERSION,
            id: JobId::new(),
            name: super::launch::name_of(program),
            task: None,
            session: None,
            uid: kept.uid,
            boot: kept.boot.clone(),
            pid: None,
            start: None,
            pgid: None,
            state: JobState::Starting,
            started_at: now,
            ends_at: now.saturating_add(ms(timeout)),
            adopted: false,
            seen: Vec::new(),
            stopping: None,
            ended: None,
            log_resets: 0,
            clock_ahead: None,
        });
        self.write(record).await
    }

    pub(in crate::daemon) async fn launched(
        self: &Arc<Self>,
        noted: &mut Noted,
        pid: i32,
    ) -> Result<()> {
        let Some(mut record) = noted.0.clone() else {
            return Ok(());
        };
        record.start = Some(backstage_core::process::start(pid).map_err(unrecorded)?);
        record.pid = Some(pid);
        record.pgid = Some(pid);
        record.state = JobState::Running;
        *noted = self.write(record).await?;
        Ok(())
    }

    pub(in crate::daemon) async fn watched(self: &Arc<Self>, noted: &mut Noted) {
        let Some(mut record) = noted.0.clone() else {
            return;
        };
        let commands = self.clone();
        let looked = tokio::task::spawn_blocking(move || {
            let kept = commands.0.as_ref()?;
            let leader = record.identity()?;
            let processes = Live.of_user(kept.uid).ok()?;
            let before = record.seen.clone();
            observe(&mut record.seen, &leader, &processes, |pid| {
                Live.session(pid)
            });
            if record.seen != before {
                kept.store().write(&record).ok()?;
            }
            Some(record)
        });
        if let Ok(Some(record)) = looked.await {
            noted.0 = Some(record);
        }
    }

    pub(in crate::daemon) async fn settled(self: &Arc<Self>, noted: Noted) {
        let Some(record) = noted.0 else {
            return;
        };
        let commands = self.clone();
        let _ = tokio::task::spawn_blocking(move || {
            if let Some(kept) = &commands.0 {
                kept.store().forget(&record.id);
            }
        })
        .await;
    }

    async fn write(self: &Arc<Self>, record: Box<Record>) -> Result<Noted> {
        let commands = self.clone();
        tokio::task::spawn_blocking(move || {
            if let Some(kept) = &commands.0 {
                kept.store().write(&record).map_err(unrecorded)?;
            }
            Ok(Noted(Some(record)))
        })
        .await
        .unwrap_or_else(|error| Err(super::Jobs::unavailable().with_source(error)))
    }

    pub(super) fn hand_over(&self, jobs: &mut Store) {
        let Some(kept) = &self.0 else {
            return;
        };
        let mut store = kept.store();
        for found in store.scan().found {
            let mut record = match found {
                Found::Record(record) => record,
                Found::Unreadable(id) => {
                    eprintln!("A command's record names no process or could not be read: {id}");
                    if store.unstarted(&id) {
                        store.forget(&id);
                    }
                    continue;
                }
            };
            record.state = JobState::Stopping;
            record.stopping = Some(Stopping::new(How::Stopped, now_ms(), ms(JOB_GRACE)));
            if jobs.put(&record) {
                store.forget(&record.id);
            }
        }
    }
}
