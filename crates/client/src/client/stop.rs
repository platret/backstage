//! The person's Stop and Resume: kept on the person's side first, told to
//! the helper's input service, and ending the helper's background jobs.
//! Agents' commands read it before they change the helper, and a command
//! under way hears of it from either side's saved marker.
use super::{Actor, Client};
use crate::jobs;
use backstage_control::{Stop, StopEvent, Telling};
use backstage_core::{
    desktop::Kind,
    error::{Code, Error, Result},
    protocol::{JOBS_STOPPED, JobReply},
    session::{HOLD, has_capability},
    transport::Transport,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::time::{Duration, Instant};

const TELLING: Duration = Duration::from_secs(10);
const TELLING_LOOK: Duration = Duration::from_millis(50);

struct Untold {
    why: String,
    error: Option<Error>,
}

impl Untold {
    fn uncertain(&self) -> bool {
        self.error.as_ref().is_some_and(|error| error.uncertain)
    }
}

#[derive(Default)]
struct JobsTold {
    jobs: Option<Value>,
    warnings: Vec<String>,
    confirmed: bool,
}

impl Client {
    /// Stop agents in the helper (`on`), or let them go on. Stopping ends
    /// an agent's input under way and refuses its next actions; the person
    /// keeps the viewer. Only the person resumes, through a viewer. An input
    /// service too old to stop is refused.
    ///
    /// # Errors
    ///
    /// Returns input-service, transport or local stop-marker failures. A partial result may
    /// have changed one stop marker; follow its uncertainty and recovery information.
    pub async fn hold(&self, on: bool) -> Result<Value> {
        if on {
            self.stop().await
        } else {
            self.resume().await
        }
    }

    async fn stop(&self) -> Result<Value> {
        let noted = self.controller.advance_stop(StopEvent::Stop);
        self.tell_stop(noted.map(drop)).await
    }

    pub async fn settle_stop(&self) -> bool {
        let telling = self.controller.telling_stop();
        let unsettled = self.controller.stop_state() == Stop::Stopping;
        if unsettled && !matches!(telling, Telling::Busy) {
            let _ = self.tell_stop(Ok(())).await;
        }
        unsettled
    }

    async fn tell_stop(&self, noted: Result<()>) -> Result<Value> {
        let (input, jobs) = tokio::join!(self.tell_input(true), self.end_jobs_for_stop());
        let confirmed = jobs.confirmed
            && matches!(&input, Ok(reply) if reply["kept"] != false && reply["uncertain"] != true);

        let mut warnings = Vec::new();
        let mut reply = match (input, &noted) {
            (Ok(reply), _) => {
                if reply["kept"] == false {
                    warnings.push(
                        "The helper could not save this, so it lasts only until its input restarts"
                            .to_owned(),
                    );
                }
                reply
            }
            (Err(untold), Ok(())) => {
                warnings.push(format!(
                    "{} Agents are stopped here all the same.",
                    untold.why
                ));
                let mut reply = json!({"ok": true, "held": true, "kept": true});
                if untold.uncertain() {
                    reply["uncertain"] = json!(true);
                }
                reply
            }
            (Err(untold), Err(error)) => {
                let mut failed = Error::new(
                    error.code,
                    format!(
                        "Agents may still be running: the Stop could not be saved ({}). {}",
                        error.error.trim_end_matches('.'),
                        untold.why
                    ),
                );
                failed.uncertain = untold.uncertain();
                return Err(failed);
            }
        };

        match noted {
            Ok(()) if confirmed => {
                let _ = self.controller.advance_stop(StopEvent::HelperStopped);
            }
            Ok(()) => {}
            Err(error) => {
                reply["kept"] = json!(false);
                warnings.push(format!(
                    "Agents are stopped in the helper, but the Stop could not be saved here: {}",
                    error.error
                ));
            }
        }
        if let Some(jobs) = jobs.jobs {
            reply["jobs"] = jobs;
        }
        warnings.extend(jobs.warnings);
        if !warnings.is_empty() {
            reply["warnings"] = json!(warnings);
        }
        Ok(reply)
    }

    async fn resume(&self) -> Result<Value> {
        if self.actor != Actor::Viewer {
            return Err(Error::new(
                Code::Stopped,
                "Only the person resumes agents, from the Backstage menu bar",
            ));
        }

        let _telling = self.tell_alone().await?;
        let pressed = self.controller.stop_pressed();
        let noted = match self.controller.advance_stop(StopEvent::Resume) {
            Err(error) if error.code == Code::Busy => return Err(error),
            noted => noted,
        };
        let released = match self.release_stop().await {
            Ok(reply) => self.let_jobs_start().await.map(|()| reply),
            Err(error) => Err(error),
        };
        let reply = match released {
            Ok(reply) => reply,
            Err(error) => {
                let _ = self.controller.advance_stop(StopEvent::ResumeFailed);
                return Err(error);
            }
        };
        let after = if noted.is_err() {
            self.controller.forget_stop(pressed)?
        } else {
            self.controller.advance_stop(StopEvent::HelperResumed)?
        };
        if after.holds() {
            let _ = self.tell_stop(Ok(())).await;
            return Err(Error::stopped());
        }
        Ok(reply)
    }

    async fn tell_alone(&self) -> Result<Telling> {
        let started = Instant::now();
        loop {
            let telling = self.controller.telling_stop();
            if !matches!(telling, Telling::Busy) {
                return Ok(telling);
            }
            if started.elapsed() >= TELLING {
                return Err(Error::new(
                    Code::Busy,
                    "Another Stop or Resume is still being passed to the helper. Try again.",
                ));
            }
            tokio::time::sleep(TELLING_LOOK).await;
        }
    }

    async fn release_stop(&self) -> Result<Value> {
        let untold = match self.tell_input(false).await {
            Ok(reply) => return Ok(reply),
            Err(untold) => untold,
        };
        if let Some(error) = untold.error {
            return Err(error);
        }
        if !matches!(self.service_stop_saved(), Ok(false)) {
            return Err(Error::new(
                Code::Stopped,
                format!("{} Recover input before agents can resume.", untold.why),
            ));
        }
        Ok(json!({
            "ok": true,
            "held": false,
            "kept": true,
            "warnings": [format!("{} Agents are free to go on here all the same.", untold.why)],
        }))
    }

    async fn let_jobs_start(&self) -> Result<()> {
        let told = self
            .daemon_soon()
            .call(&json!({"op": "job", "action": "resume"}))
            .await;
        let kept = self
            .transport
            .path
            .with_file_name(JOBS_STOPPED)
            .try_exists();
        let resumed = match told {
            Ok(reply) => {
                reply["uncertain"] != true
                    && (reply["ok"] == true || reply["code"] == "bad-request")
            }
            Err(error) => error.code == Code::Io && !error.uncertain && matches!(kept, Ok(false)),
        };
        if resumed {
            return Ok(());
        }
        Err(Error::new(
            Code::Stopped,
            "The helper still keeps background jobs stopped, so agents stay stopped. Run backstage restart, then resume again.",
        ))
    }

    fn daemon_soon(&self) -> Transport {
        Transport {
            timeout: Duration::from_secs(2),
            ..self.transport.clone()
        }
    }

    async fn tell_input(&self, on: bool) -> std::result::Result<Value, Untold> {
        let untold = |why: &str| Untold {
            why: why.to_owned(),
            error: None,
        };
        let Ok(hello) = self.input_transport().call(&json!({"op": "hello"})).await else {
            return Err(untold("The helper's input service isn't running."));
        };
        if !has_capability(&hello, HOLD) {
            return Err(untold("The helper's input service is from an older build."));
        }
        self.native_request(json!({"op": "hold", "on": on}))
            .await
            .map_err(|error| Untold {
                why: if error.uncertain {
                    "The helper's input service may or may not have been told.".to_owned()
                } else {
                    format!(
                        "The helper's input service reported a problem while {}: {}.",
                        if on { "stopping" } else { "resuming" },
                        error.error.trim_end_matches('.')
                    )
                },
                error: Some(error),
            })
    }

    /// Ask the helper daemon to end every background job for the person's
    /// Stop, within two seconds and never under control, so the person is
    /// never queued.
    async fn end_jobs_for_stop(&self) -> JobsTold {
        let daemon = self.daemon_soon();
        let request = json!({"op": "job", "action": "stop-all", "reason": "person"});
        let unconfirmed = |warning: &str| JobsTold {
            warnings: vec![warning.to_owned()],
            ..JobsTold::default()
        };
        const DOUBTFUL: &str = "Backstage could not confirm that every background job was stopped";
        match daemon.call(&request).await {
            // A job it would not signal, could not see, or whose record it
            // cannot read may still run.
            Ok(reply) if reply["ok"] == true => {
                let jobs = match JobReply::deserialize(&reply) {
                    Ok(JobReply::StopAll(jobs)) if reply["uncertain"] != true => jobs,
                    _ => return unconfirmed(DOUBTFUL),
                };
                let left = jobs.refused.len() + jobs.unknown.len() + jobs.unresolved.len();
                let warning = (left > 0).then(|| {
                    let (plural, them) = if left == 1 { ("", "it") } else { ("s", "them") };
                    format!(
                        "The helper did not stop {left} background job{plural}, as it could not tell they are still Backstage's; backstage job list --all shows {them}"
                    )
                });
                let unsaved = jobs.unsaved.then(|| {
                    "The helper could not save this, so background jobs can start again once its service restarts"
                        .to_owned()
                });
                JobsTold {
                    confirmed: !jobs.unsaved,
                    jobs: Some(json!(jobs)),
                    warnings: warning.into_iter().chain(unsaved).collect(),
                }
            }
            // A daemon that keeps no jobs has none to end.
            Ok(reply) if reply["code"] == "bad-request" && reply["uncertain"] != true => JobsTold {
                confirmed: true,
                ..JobsTold::default()
            },
            // It answered, but could not stop or account for every job.
            Ok(reply) if reply["code"] == "job" => unconfirmed(DOUBTFUL),
            // A removed socket does not acknowledge a request already sent.
            Err(error)
                if error.code == Code::Io && !error.uncertain && !jobs::daemon_listens(self) =>
            {
                unconfirmed(
                    "The helper isn't running. A background job left there ends as soon as it runs again",
                )
            }
            _ => unconfirmed("Backstage could not reach the helper to end its background jobs"),
        }
    }

    /// Once the person stops agents: either side's saved marker appears.
    pub(super) async fn stopped_while_running(&self) {
        loop {
            tokio::time::sleep(Duration::from_millis(300)).await;
            if self.stop_marked() {
                return;
            }
        }
    }

    /// Refuse an agent's command that would change the helper while the
    /// person has stopped agents. The input service and the helper daemon
    /// refuse it too. The stop's saved marker counts too, so a stopped helper
    /// whose input service is down still refuses.
    ///
    /// # Errors
    ///
    /// Returns stopped when a local marker or successful input-service reply reports a hold.
    /// An unavailable service alone does not establish a hold; later input admission still
    /// checks the service and its authority.
    pub async fn require_going(&self) -> Result<()> {
        if self.actor == Actor::Viewer {
            return Ok(());
        }

        let marked = self.stop_marked();
        let hello = self.input_transport().call(&json!({"op": "hello"})).await;
        if marked || hello.is_ok_and(|hello| hello["held"] == true) {
            return Err(Error::stopped());
        }

        Ok(())
    }

    /// Whether a Stop is saved on either side: the input service's own
    /// marker, or the person's note.
    pub(crate) fn stop_marked(&self) -> bool {
        matches!(self.service_stop_saved(), Ok(true)) || self.controller.stop_noted()
    }

    /// Whether the input service has a Stop saved, as it keeps one across
    /// its restarts.
    fn service_stop_saved(&self) -> std::io::Result<bool> {
        match self.desktop().kind() {
            Kind::User(login) => crate::user::service::service_stop_saved_in(self, login),
        }
    }
}

#[cfg(test)]
#[path = "stop_tests.rs"]
mod tests;
