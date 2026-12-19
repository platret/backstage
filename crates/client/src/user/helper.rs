use super::setup::migrate;
use crate::{client::Client, console_agents::answered, user::capability::doctor_report};
use backstage_control::Controller;
use backstage_core::{
    account::{Account, account_with_uid},
    config::home,
    error::Result,
    session::{
        Absence,
        helper::{Answer, Facts, Setup, State},
        silent,
    },
    user::logins,
};
use backstage_daemon::user::setup::pairing::{self, Pairing};
use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
    time::Duration,
};

const MARKER_CHECK: Duration = Duration::from_millis(50);

#[derive(Clone, Debug)]
pub struct Look {
    pub facts: Facts,
    pub absence: Option<Absence>,
}

impl Look {
    pub fn state(&self) -> State {
        self.facts.state()
    }
}

pub async fn look(client: &Client, status: &Value) -> Look {
    let uid = client.desktop().user().uid;
    let answer = answer(client, status);
    let controller = client.controller.clone();
    tokio::task::spawn_blocking(move || read(&controller, uid, answer))
        .await
        .unwrap_or(Look {
            facts: Facts {
                setup: Setup::NotChosen,
                answer,
                signed_in: None,
                uncertain: true,
            },
            absence: None,
        })
}

fn answer(client: &Client, status: &Value) -> Answer {
    if answered(status) {
        let report = doctor_report(status.clone(), client.desktop().user()).diagnosis;
        Answer::Seen {
            permitted: crate::setup::missing(status).is_empty(),
            on_screen: status["session"]["onConsole"] == true,
            ready: report.ready && report.observation.input_build_current(),
        }
    } else if silent(status) {
        Answer::Silent
    } else {
        Answer::Unreachable
    }
}

pub(crate) fn read(controller: &Controller, uid: u32, answer: Answer) -> Look {
    let account = account_with_uid(uid);
    let signed_in = logins::logged_in(uid);
    let unsettled = controller
        .pending_causes_within(MARKER_CHECK)
        .map_or(true, |causes| causes.iter().any(|cause| !cause.running));
    let setup = account
        .as_ref()
        .ok()
        .and_then(Option::as_ref)
        .map_or(Setup::NotChosen, setup);
    Look {
        facts: Facts {
            setup,
            answer,
            signed_in,
            uncertain: unsettled || account.is_err(),
        },
        absence: (answer == Answer::Silent)
            .then(|| logins::absence_of(account, signed_in))
            .flatten(),
    }
}

pub fn setup(helper: &Account) -> Setup {
    if migrate::in_effect_for(helper.uid, &helper.home) {
        return if migrate::settled(helper.uid) {
            Setup::Finished
        } else {
            Setup::Installed
        };
    }
    match requested(nix::unistd::getuid().as_raw(), helper) {
        Some(request) if receipt(helper.uid).is_ok_and(|path| handed_over(&path, &request)) => {
            Setup::Installed
        }
        Some(request) if pairing::accepted(&request) => Setup::Allowed,
        Some(_) => Setup::Asked,
        None => Setup::NotChosen,
    }
}

pub fn requested(controller: u32, helper: &Account) -> Option<Pairing> {
    pairing::request().filter(|request| {
        request.controller_uid == controller
            && request.helper_uid == helper.uid
            && request.helper_name == helper.name
    })
}

pub fn receipt(uid: u32) -> Result<PathBuf> {
    Ok(home()?
        .join("Library/Application Support/Backstage")
        .join(format!("helper-{uid}.acceptance.json")))
}

pub fn handed_over(receipt: &Path, request: &Pairing) -> bool {
    fs::read(receipt)
        .ok()
        .is_some_and(|bytes| serde_json::to_vec(request).is_ok_and(|expected| bytes == expected))
}

#[cfg(test)]
#[path = "helper_tests.rs"]
mod tests;
