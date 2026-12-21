//! Grok Build, called Cursor before, loads a copied local plugin. Its
//! settings and marketplace cache stay untouched; registration is independent of a running host session.
use super::{Agent, Presence, Probe, Removal, connection_lock, problem};
use backstage_core::error::Result;
use backstage_core::host::{Host, HostSession};
use serde_json::{Value, json};
use std::{
    io::Read,
    path::{Path, PathBuf},
};

mod store;

/// The variable Grok Build's agent shells name their conversation in, when
/// Grok Build passes a session start's `env` on to them.
const CONVERSATION: &str = "BACKSTAGE_CURSOR_SESSION";
/// The app's bundle names, newest first. The renamed app keeps its old
/// executable name and plugin folder.
const APPS: [&str; 2] = ["Grok Build.app", "Cursor.app"];
/// The most a hook's input may hold.
const HOOK_INPUT: u64 = 1 << 20;

/// Grok Build's plugin loader uses HOME/.cursor even when its CLI authentication
/// configuration is redirected with CURSOR_CONFIG_DIR.
pub(super) fn home() -> Result<PathBuf> {
    std::env::var_os("HOME")
        .filter(|home| !home.is_empty())
        .map(|home| PathBuf::from(home).join(".cursor"))
        .ok_or_else(|| problem("Grok Build's home folder could not be found"))
}

pub(super) fn presence() -> Presence {
    let person = std::env::var_os("HOME").map(PathBuf::from);
    let applications = [
        Some(PathBuf::from("/Applications")),
        person.map(|p| p.join("Applications")),
    ];
    if applications
        .into_iter()
        .flatten()
        .any(|folder| app_in(&folder))
    {
        return Presence::Installed("Grok Build app".into());
    }
    if super::process::cursor_executable().is_none() {
        return Presence::Missing;
    }
    super::process::presence(Agent::Cursor)
}

fn app_in(folder: &Path) -> bool {
    APPS.iter()
        .any(|app| folder.join(app).join("Contents/MacOS/Cursor").is_file())
}

pub(super) fn probe() -> Probe {
    Probe {
        presence: presence(),
        connection: Some(home().and_then(|root| store::connected(&root)).map(Some)),
        // A registration is not evidence that enterprise policy allowed it,
        // or that a particular running Grok Build window loaded the plugin.
        verification: Some("registration"),
    }
}

pub(super) fn recorded() -> bool {
    home().is_ok_and(|root| store::recorded(&root))
}

pub(super) fn connected() -> Result<bool> {
    store::connected(&home()?)
}

pub(super) fn change(marketplace: Option<&Path>) -> Result<Removal> {
    let _lock = connection_lock()?;
    if super::stopping() {
        return Err(problem("Backstage is stopping"));
    }
    store::change(&home()?, marketplace, || {
        if super::stopping() {
            Err(problem(
                "Backstage is stopping; reconnect Grok Build to finish recovery",
            ))
        } else {
            Ok(())
        }
    })
}

/// Answer a Grok Build command hook with its native JSON shape. The hidden CLI
/// route always requests JSON, so no human output or result envelope is added.
pub async fn hook(config: &Path, event: &str, input: impl Read) -> Value {
    match event {
        "session-start" => {
            let session = conversation(input);
            let readiness = super::brief(config, session.as_ref()).await;
            let mut reply = json!({"additional_context":format!(
                "{readiness}\nFor GUI work, read the backstage skill and automatically open the live view \
                 with show_screen in the Grok Build app before starting. Requests to watch, show the helper \
                 screen or take over mean open that view; do not ask the person to name a tool. \
                 To take over, the person clicks Controls, then Take Control. Grok Build Agent CLI \
                 uses backstage monitor instead. Only the person operates the view's Stop, Resume, \
                 Take Control and Give Back; never call those MCP tools yourself."
            )});
            // The conversation, for the agent's shell commands to name as
            // their session; a label only.
            if let Some(session) = session {
                reply["env"] = json!({ CONVERSATION: session.id() });
            }
            reply
        }
        "before-shell" => guard(input),
        _ => denied("Backstage received an unknown Grok Build hook event"),
    }
}

/// The conversation a session start names, as a host session, when its
/// `conversation_id` is a plain id. Input that cannot be read is none.
fn conversation(input: impl Read) -> Option<HostSession> {
    session_in(input, Host::Cursor, "conversation_id")
}

pub(super) fn session_in(input: impl Read, host: Host, field: &str) -> Option<HostSession> {
    let value: Value = serde_json::from_slice(&hook_input(input)?).ok()?;
    HostSession::new(host, value[field].as_str()?)
}

/// What the host sent a hook, when it is at most [`HOOK_INPUT`] bytes.
fn hook_input(input: impl Read) -> Option<Vec<u8>> {
    backstage_core::files::read_limited(input, HOOK_INPUT)
}

fn denied(message: &str) -> Value {
    json!({"permission":"deny", "user_message":message, "agent_message":message})
}

fn guard(input: impl Read) -> Value {
    let Some(bytes) = hook_input(input) else {
        return denied("Backstage could not read Grok Build's shell request");
    };
    let value: Value = match serde_json::from_slice(&bytes) {
        Ok(value) => value,
        Err(_) => return denied("Backstage received an invalid Grok Build shell request"),
    };
    let Some(command) = value["command"].as_str() else {
        return denied("Backstage received a Grok Build shell request without a command");
    };
    if command.contains("BACKSTAGE_ACTOR") {
        return denied(
            "Only the person resumes agents or acts as the person in Backstage. Ask them to use the Backstage menu bar.",
        );
    }
    json!({"permission":"allow"})
}

#[cfg(test)]
#[path = "cursor_tests.rs"]
mod tests;
