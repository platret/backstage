//! A cleanup's hands in the real helper: its app list, Backstage's own quit
//! script, the environment worker, and the copy root, under the control
//! the cleanup holds.
use super::{
    plan::{Collection, Job},
    receipt::Reason,
    run::{Hands, JobEnd, Quitted, WindowEnd},
    targets::{still_in_installs, still_running},
    used::{person_controlled, used},
};
use crate::{
    activity_log,
    agent::{self, Quitting, Standing},
    app_selection::Process,
    client::{Actor, AppList, Client},
    collect::{self, Intact},
    environment::{self, InstallState, PlanState, RemovalReply, Undone},
    handoff::Copies,
    host_session::Key,
    task::BrowserWindow,
};
use backstage_control::Ownership;
use backstage_core::{
    error::{Code, Error, Result},
    files::Token,
    protocol::{JobId, Shown},
    time::now_ms,
};
use std::time::{Duration, Instant};

pub(super) struct Live<'a> {
    client: &'a Client,
    /// The control a cleanup that acts holds; none for a preview, which
    /// only reads.
    ownership: Option<&'a Ownership>,
    copies: Copies,
    /// Whether an earlier outcome was unknown when control was taken.
    unknown: bool,
    by_itself: bool,
    began: u64,
}

pub(super) fn others_wait(client: &Client) -> bool {
    client.controller.gives_way() || !client.controller.waiting_notes().is_empty()
}

impl<'a> Live<'a> {
    /// Hands that only read, for a preview.
    pub(super) fn reading(client: &'a Client) -> Self {
        Self {
            client,
            ownership: None,
            copies: Copies::of(&client.desktop()),
            unknown: false,
            by_itself: false,
            began: now_ms(),
        }
    }

    /// Hands that act under `ownership`.
    pub(super) fn acting(
        client: &'a Client,
        ownership: &'a Ownership,
        unknown: bool,
        by_itself: bool,
    ) -> Self {
        Self {
            ownership: Some(ownership),
            unknown,
            by_itself,
            ..Self::reading(client)
        }
    }

    fn held(&self) -> Result<&Ownership> {
        self.ownership
            .ok_or_else(|| Error::new(Code::State, "A cleanup preview changes nothing"))
    }
}

impl Hands for Live<'_> {
    fn copies(&self) -> &Copies {
        &self.copies
    }

    async fn apps(&self) -> Result<AppList> {
        self.client.running_apps().await
    }

    async fn plan_states(&self, ids: &[Token]) -> Result<Vec<PlanState>> {
        environment::plan_states(self.client, ids).await
    }

    async fn installs(&self, ids: &[Token]) -> Result<Vec<InstallState>> {
        environment::install_states(self.client, ids).await
    }

    async fn quit(
        &self,
        processes: &[Process],
        folders: &[String],
        installs: &[Token],
    ) -> Result<Quitted> {
        let ownership = self.held()?;
        if self.by_itself {
            let names: Vec<&str> = processes.iter().map(|app| app.name.as_str()).collect();
            return Ok(Quitted::TimedOut(format!(
                "{} still runs from this session's copies or installed apps",
                names.join(", ")
            )));
        }
        let started = Instant::now();
        // Done once nothing in a fresh list runs from the task's bundles,
        // whatever it is called.
        let left = |apps: &AppList, _: &[u64]| {
            still_running(apps, folders)
                .into_iter()
                .map(|app| match app.name() {
                    Some(name) if !name.is_empty() => name.to_owned(),
                    _ => format!("process {}", app.pid()),
                })
                .collect()
        };
        let quitting =
            agent::quit_until(self.client, ownership, processes, left, agent::QUIT_WAIT).await?;
        if let Quitting::TimedOut { still } = quitting {
            return Ok(Quitted::TimedOut(format!(
                "{} did not quit within {} seconds",
                still.join(", "),
                agent::QUIT_WAIT.as_secs()
            )));
        }

        // Processes that are not apps, such as helpers running from an
        // install, are seen only by the helper's own process list.
        loop {
            let answer = environment::install_states(self.client, installs).await?;
            let still = still_in_installs(&answer);
            if still == 0 {
                return Ok(Quitted::Gone);
            }
            if started.elapsed() >= agent::QUIT_WAIT {
                return Ok(Quitted::TimedOut(format!(
                    "{} running from an installed app did not quit within {} seconds",
                    backstage_core::name::count(still, "process"),
                    agent::QUIT_WAIT.as_secs()
                )));
            }
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
    }

    async fn undo_plan(&self, plan: &Token) -> Result<Undone> {
        environment::undo_plan(self.client, self.held()?, plan).await
    }

    async fn remove_install(&self, install: &Token) -> Result<RemovalReply> {
        if self.by_itself {
            return Ok(RemovalReply::Unfinished(
                "Backstage leaves installed apps until a cleanup is asked for".into(),
            ));
        }
        environment::remove_app(self.client, self.held()?, install)
            .await
            .map(RemovalReply::read)
    }

    fn intact(&self, collection: &Collection) -> Intact {
        match self.client.output_dir() {
            Ok(output) => collect::intact(output, Some(&collection.task), &collection.receipt),
            Err(_) => Intact {
                unknown: true,
                ..Intact::default()
            },
        }
    }

    async fn job(&self, id: &JobId) -> Result<Shown> {
        crate::jobs::show(self.client, id).await
    }

    async fn jobs_of(&self, session: &Key, task: Option<&Key>) -> Result<Vec<Job>> {
        Ok(crate::jobs::of_session(self.client, session, task)
            .await?
            .into_iter()
            .filter_map(|job| {
                Some(Job {
                    task: job.task?,
                    id: job.id,
                    name: job.name,
                })
            })
            .collect())
    }

    async fn stop_job(&self, task: &Key, id: &JobId) -> Result<JobEnd> {
        self.held()?;
        if self.by_itself {
            return Err(Error::new(
                Code::Job,
                "A background job of this session still runs",
            ));
        }
        let reply = crate::jobs::stop_for_cleanup(self.client, task, id).await?;
        Ok(JobEnd::read(&reply))
    }

    async fn close_window(
        &self,
        window: &BrowserWindow,
        opened: u64,
        session: &Key,
    ) -> Result<WindowEnd> {
        let ownership = self.held()?;
        match agent::window_stands(self.client, window).await? {
            Standing::Gone => return Ok(WindowEnd::AlreadyGone),
            Standing::Hidden => return Ok(WindowEnd::Left(Reason::Hidden)),
            Standing::Shown => {}
        }
        let output = self.client.output_dir()?;
        let (Some(controlled), Some(mut rows)) = (
            person_controlled(output, opened),
            activity_log::checked_since(output, opened),
        ) else {
            return Ok(WindowEnd::Left(Reason::UseUnknown));
        };
        if controlled {
            return Ok(WindowEnd::Left(Reason::PersonUsed));
        }
        rows.retain(|row| row.at_ms().is_some_and(|at| at < self.began));
        if let Some(reason) = used(&rows, window, session) {
            return Ok(WindowEnd::Left(reason));
        }
        Ok(
            if agent::close_window(self.client, ownership, window).await? {
                WindowEnd::Closed
            } else {
                WindowEnd::Left(Reason::StillOpen)
            },
        )
    }

    fn unknown(&self) -> bool {
        self.unknown
    }

    fn stopped(&self) -> bool {
        // A Stop is for agents: the person's own cleanup goes on.
        self.client.actor == Actor::Agent && self.client.stop_marked()
    }

    fn interrupted(&self) -> bool {
        self.client.controller.interrupt().asked().is_some()
            || (self.by_itself && others_wait(self.client))
    }
}
