//! The busy replies: who holds control when a command cannot take it (the
//! person through a viewer, another Backstage command, or a command an agent
//! started with `run`), and how long it waited first.
use super::Purpose;
use backstage_core::error::{Code, Error, Holder};
use std::time::Duration;

/// A wait in whole seconds, rounded to the nearest, as a reply says how
/// long Backstage waited: a full 30-second wait that ends a few milliseconds
/// short of it is 30, as its message says.
pub(crate) fn seconds(waited: Duration) -> u64 {
    waited.saturating_add(Duration::from_millis(500)).as_secs()
}

/// Busy because the person has control through a viewer: never waited for.
/// `waited` is how long a controller given a wait had waited by then.
pub(super) fn busy_person(waited: Option<Duration>) -> Error {
    let error =
        Error::new(Code::Busy, backstage_core::error::PERSON_HAS_CONTROL).held_by(Holder::Person);
    match waited {
        Some(waited) => error.with("waited", serde_json::json!(seconds(waited))),
        None => error,
    }
}

/// Busy because another Backstage command kept control for all of `wait`, after
/// this try `waited` that long; a controller given no wait answers at once.
/// A command Backstage.app runs takes the lock too, so "agent" is another Backstage
/// command, usually another agent's. `paused` is its process when it is
/// suspended, as it then keeps control until someone continues or ends it.
pub(super) fn busy_agent(waited: Option<Duration>, wait: Duration, paused: Option<i32>) -> Error {
    let message = match waited {
        _ if paused.is_some() => format!(
            "The Backstage command that has control is paused (process {}). It keeps control until it is continued or quit.",
            paused.unwrap_or_default()
        ),
        Some(_) => format!(
            "Another Backstage command, often another agent's, kept control for all of the {} seconds Backstage could wait.",
            seconds(wait)
        ),
        None => "Another Backstage controller is active: wait for it to finish, or release it in the viewer."
            .to_owned(),
    };

    let mut error = Error::new(Code::Busy, message).held_by(Holder::Agent);
    if let Some(process) = paused {
        error = error.with("pausedProcess", serde_json::json!(process));
    }
    match waited {
        Some(waited) => error
            .with("waited", serde_json::json!(seconds(waited)))
            .with(
                "next",
                serde_json::json!(backstage_core::error::advice::WAITED),
            ),
        None => error,
    }
}

/// Busy because `message` names commands agents started with `run` that
/// still run: held by an agent, so nobody is told to recover them, and
/// marked as a running command for programs to tell from a held lock.
pub(super) fn busy_running(message: impl Into<String>) -> Error {
    Error::new(Code::Busy, message)
        .held_by(Holder::Agent)
        .with("running", serde_json::json!("command"))
        .with(
            "next",
            serde_json::json!(backstage_core::error::advice::COMMAND_RUNNING),
        )
}

/// Busy because a command an agent started with `run` still runs, for
/// control taken for `purpose`: setup, removal and recovery hear that
/// stopping agents ends it at once.
pub(super) fn busy_command(purpose: Purpose) -> Error {
    busy_running(match purpose {
        Purpose::Recovery => {
            "A command an agent started is still running in the helper. Wait for it to end, or stop agents to end it now."
        }
        Purpose::Change(_) => {
            "A command an agent started is still running in the helper. Wait for it to end."
        }
    })
}

/// What an agent's look at the screen hears while the person signs the
/// helper in to or out of an account, or deletes a site's data or the
/// browser's.
pub(super) const SCREEN_HIDDEN: &str =
    "The person is managing an account in the helper; the screen is hidden until they finish.";

/// Busy because the person is managing an account in the helper, so its
/// screen is hidden from agents: held by the person, as their control is.
pub(super) fn busy_private() -> Error {
    Error::new(Code::Busy, SCREEN_HIDDEN).held_by(Holder::Person)
}
