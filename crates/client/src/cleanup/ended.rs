use super::{
    apply_scope,
    live::others_wait,
    plan::Step,
    receipt::{Entry, Reason, StepState},
    scope::{Loaded, Scope, require_ended},
};
use crate::{
    client::{Actor, Client},
    environment,
    host_session::{
        Host, HostSession, Key,
        names::{name_of, names},
        store::Store as Sessions,
    },
    task::{self, Owned},
};
use backstage_core::{
    error::{Code, Error, Result},
    files::{Durability, LockFile},
    record_folder::{LISTED, RecordFolder, Records},
    time::{ms, now_ms},
};
use serde::{Deserialize, Serialize};
use std::{path::Path, time::Duration};

const FIRST_RETRY: Duration = Duration::from_secs(5 * 60);
const LAST_RETRY: Duration = Duration::from_secs(60 * 60);
const LATELY: Duration = Duration::from_secs(10 * 60);
const OVERDUE: &str = "An ended session's copies or browser windows are still in the helper. Backstage takes them away once the menu bar runs and the disk has room";
const ITSELF: &str = "backstage-cleanup";
const DAY: Duration = Duration::from_secs(24 * 60 * 60);

static TRIES: Records = Records {
    folder: "undoing",
    noun: "rollback",
    lock_wait: Duration::ZERO,
    durability: Durability::Kernel,
    bytes: 16 * 1024,
};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "camelCase")]
pub(super) enum Standing {
    Waiting { why: String },
    Failed { times: u32, next: u64, why: String },
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum CameTo {
    Undone,
    MustWait(String),
    Failed(String),
}

impl Standing {
    fn after(before: Option<Self>, came_to: CameTo, now: u64) -> Option<Self> {
        match (before, came_to) {
            (_, CameTo::Undone) => None,
            (Some(failed @ Self::Failed { .. }), CameTo::MustWait(_)) => Some(failed),
            (None | Some(Self::Waiting { .. }), CameTo::MustWait(why)) => {
                Some(Self::Waiting { why })
            }
            (None | Some(Self::Waiting { .. }), CameTo::Failed(why)) => Some(Self::Failed {
                times: 1,
                next: now + ms(FIRST_RETRY),
                why,
            }),
            (Some(Self::Failed { times, .. }), CameTo::Failed(why)) => {
                let pause = FIRST_RETRY.saturating_mul(2_u32.saturating_pow(times));
                Some(Self::Failed {
                    times: times.saturating_add(1),
                    next: now + ms(pause.min(LAST_RETRY)),
                    why,
                })
            }
        }
    }

    fn due(&self, now: u64) -> bool {
        match self {
            Self::Waiting { .. } => true,
            Self::Failed { next, .. } => *next <= now || *next > now + ms(LAST_RETRY),
        }
    }

    pub(super) fn sentence(&self) -> String {
        match self {
            Self::Waiting { why } => format!("Backstage is waiting to clean up after it: {why}"),
            Self::Failed { times, why, .. } => format!(
                "Backstage tried to clean up after it {} and tries again by itself: {why}",
                backstage_core::name::count(*times as usize, "time")
            ),
        }
    }
}

struct Tries {
    folder: RecordFolder<Key>,
}

impl Tries {
    fn at(output: &Path) -> Self {
        Self {
            folder: RecordFolder::at(output, &TRIES),
        }
    }

    fn recovery() -> Key {
        Key::digest("recovery")
    }

    fn ran() -> Key {
        Key::digest("ran")
    }

    fn expired() -> Key {
        Key::digest("held installs")
    }

    fn alone(&self) -> Result<LockFile> {
        self.folder.make()?;
        self.folder.lock()
    }

    fn standing(&self, key: &Key) -> Option<Standing> {
        self.folder.read_json(key)
    }

    fn due(&self, key: &Key, now: u64) -> bool {
        self.standing(key).is_none_or(|standing| standing.due(now))
    }

    fn note(&self, key: &Key, came_to: CameTo) -> Result<()> {
        let before = self.standing(key);
        let after = Standing::after(before.clone(), came_to, now_ms());
        match &after {
            _ if after == before => Ok(()),
            Some(standing) => self.folder.write_json(key, standing),
            None => {
                self.folder.remove(key);
                Ok(())
            }
        }
    }

    fn forget_all_but(&self, sessions: &[Key]) {
        let own = [Self::ran(), Self::recovery(), Self::expired()];
        for key in self.folder.listed(LISTED) {
            if !sessions.contains(&key) && !own.contains(&key) {
                self.folder.remove(&key);
            }
        }
    }

    fn within(&self, pause: Duration, key: &Key) -> bool {
        self.folder
            .read_json::<u64>(key)
            .is_some_and(|at| now_ms().abs_diff(at) < ms(pause))
    }
}

pub async fn undo_ended(client: &Client) -> Result<()> {
    let client = unasked(client);
    let output = client.output_dir()?;
    let tries = Tries::at(output);
    let _alone = match tries.alone() {
        Err(error) if error.code == Code::Busy => return Ok(()),
        alone => alone?,
    };
    tries.folder.write_json(&Tries::ran(), &now_ms())?;

    let sessions = ended_with_work(output);
    tries.forget_all_but(&sessions);
    if client.stop_marked() {
        return Ok(());
    }
    undo_due(&client, output, &tries, &sessions).await?;
    expire_held(&client, &tries).await
}

async fn undo_due(client: &Client, output: &Path, tries: &Tries, sessions: &[Key]) -> Result<()> {
    let now = now_ms();
    let due: Vec<&Key> = sessions
        .iter()
        .filter(|session| tries.due(session, now))
        .collect();
    if due.is_empty() {
        return Ok(());
    }
    if let Err(error) = ready(client, output, tries).await {
        for session in due {
            tries.note(session, CameTo::MustWait(error.error.clone()))?;
        }
        return Ok(());
    }
    for session in due {
        if others_wait(client) {
            break;
        }
        tries.note(session, undo(client, output, session).await)?;
    }
    Ok(())
}

async fn expire_held(client: &Client, tries: &Tries) -> Result<()> {
    if tries.within(DAY, &Tries::expired()) || others_wait(client) {
        return Ok(());
    }
    if client.identity().await.is_err() {
        return Ok(());
    }
    let Ok(ownership) = client.controller.acquire(false) else {
        return Ok(());
    };
    tries.folder.write_json(&Tries::expired(), &now_ms())?;
    environment::expire_installs(client, &ownership).await
}

pub fn overdue(output: &Path) -> bool {
    let tries = Tries::at(output);
    !tries.within(LATELY, &Tries::ran())
        && (!tries.within(DAY, &Tries::expired()) || !ended_with_work(output).is_empty())
}

pub fn standing_sentences(output: &Path) -> Vec<String> {
    let tries = Tries::at(output);
    let records = Sessions::at(output).all();
    let named = names(&records);
    let late = overdue(output).then(|| OVERDUE.to_owned());
    records
        .iter()
        .filter_map(|record| {
            let standing = tries.standing(&record.key)?;
            let name = name_of(&named, &record.key, Some(record.host));
            Some(format!("{name} has ended. {}", standing.sentence()))
        })
        .chain(late)
        .collect()
}

pub(super) fn standing(output: &Path, session: &Key) -> Option<Standing> {
    Tries::at(output).standing(session)
}

fn unasked(client: &Client) -> Client {
    let mut client = client.clone();
    client.actor = Actor::Agent;
    client.host_session = None;
    client.task = None;
    client.doing = None;
    client.allow_disrupt = false;
    client.controller = client.controller.labelled(itself().as_ref());
    client
}

fn itself() -> Option<HostSession> {
    HostSession::new(Host::Named, ITSELF)
}

fn ended_with_work(output: &Path) -> Vec<Key> {
    let mut sessions: Vec<Key> = Vec::new();
    for work in task::everyone(output) {
        if work.state.live() && undone_alone(&work.owned) && !sessions.contains(&work.session) {
            sessions.push(work.session);
        }
    }
    sessions.retain(|session| ended(output, session).is_some_and(|loaded| holds_work(&loaded)));
    sessions
}

fn ended(output: &Path, session: &Key) -> Option<Loaded> {
    let loaded = Loaded::of(output, &Scope::ended(session)).ok()?;
    require_ended(&loaded.record, &loaded.tasks).ok()?;
    Some(loaded)
}

fn undone_alone(owned: &Owned) -> bool {
    match owned {
        Owned::Plan { .. } | Owned::Copy { .. } | Owned::Window(_) => true,
        Owned::Install { .. } | Owned::Launch { .. } => false,
    }
}

fn holds_work(loaded: &Loaded) -> bool {
    loaded
        .undoable()
        .iter()
        .any(|work| undone_alone(&work.owned))
}

async fn ready(client: &Client, output: &Path, tries: &Tries) -> Result<()> {
    client.identity().await?;
    let (ownership, unknown) = client.controller.acquire_for_cleanup()?;
    drop(ownership);
    if !unknown {
        return Ok(());
    }
    let now = now_ms();
    let unsettled = || {
        Error::new(
            Code::Uncertain,
            "An earlier action's outcome is unknown, and Backstage recovers it by itself only \
             when the session it belongs to has ended and nobody uses the helper",
        )
    };
    let active = Sessions::at(output)
        .all()
        .iter()
        .any(|record| record.active(now));
    let theirs = client.controller.pending_causes()?.iter().all(|cause| {
        cause.session.as_ref().is_some_and(|session| {
            *session == Key::of(Host::Named, ITSELF) || ended(output, session).is_some()
        })
    });
    if active || !theirs || others_wait(client) || !tries.due(&Tries::recovery(), now) {
        return Err(unsettled());
    }
    client.require_service_idle().await?;
    let recovered = client.recover_helper().await.and_then(|reply| {
        if reply["ok"] == true {
            return Ok(());
        }
        let why = reply["error"]
            .as_str()
            .unwrap_or("the helper did not say why");
        Err(Error::new(Code::Uncertain, why))
    });
    let came_to = match &recovered {
        Ok(()) => CameTo::Undone,
        Err(error) => refused(error),
    };
    tries.note(&Tries::recovery(), came_to)?;
    recovered
}

async fn undo(client: &Client, output: &Path, session: &Key) -> CameTo {
    let scope = Scope::ended(session);
    let loaded = match apply_scope(client, &scope).await {
        Ok(_) => Loaded::of(output, &scope),
        Err(error) => Err(error),
    };
    match loaded {
        Ok(loaded) => came_to(&loaded, &scope),
        Err(error) => refused(&error),
    }
}

fn refused(error: &Error) -> CameTo {
    let why = error.error.clone();
    match error.code {
        Code::Busy
        | Code::Stopped
        | Code::Interrupted
        | Code::OnConsole
        | Code::LoggedOut
        | Code::Input => CameTo::MustWait(why),
        _ => CameTo::Failed(why),
    }
}

fn came_to(loaded: &Loaded, scope: &Scope) -> CameTo {
    if !holds_work(loaded) {
        return CameTo::Undone;
    }
    let receipt = loaded.unfinished(scope);
    let stuck = |entry: &&Entry| {
        !matches!(entry.step, Step::RemoveInstall { .. })
            && matches!(
                entry.state,
                StepState::Failed | StepState::Blocked | StepState::Uncertain
            )
    };
    let Some(entry) = receipt
        .as_ref()
        .and_then(|receipt| receipt.steps.iter().find(stuck))
    else {
        return CameTo::MustWait("Other agents needed the helper first".into());
    };
    let why = entry.came_to.error.clone();
    match entry.reason {
        Some(Reason::Stopped) => CameTo::MustWait("Agents are stopped".into()),
        Some(Reason::InUse) => CameTo::Failed("An app still uses a copied file".into()),
        _ if entry.state == StepState::Uncertain => {
            CameTo::MustWait("Backstage does not know whether the last step finished".into())
        }
        _ => CameTo::Failed(why.unwrap_or_else(|| "A step could not be finished".into())),
    }
}

#[cfg(test)]
#[path = "ended_tests.rs"]
mod tests;
