use super::{
    elements::Scanned,
    launch::{NEW_WINDOW_WAIT, OWN_WINDOW_BROWSERS},
};
use crate::{
    client::{AppList, Client, Verified, WINDOW_LOOKUP},
    task::BrowserWindow,
};
use backstage_control::Ownership;
use backstage_core::{
    actions::{Batch, Expect},
    error::{Code, Error, Result},
    process::{Instance, Start},
    screen::{
        elements::Reference,
        windows::{Shown, Window},
    },
};
use serde_json::json;
use std::{
    collections::{BTreeMap, BTreeSet},
    time::{Duration, Instant},
};

const OTHER_BROWSERS: [&str; 2] = ["com.apple.Safari", "org.mozilla.firefox"];
const SETTLED: Duration = Duration::from_millis(500);
const CLOSING: Duration = Duration::from_secs(3);
const CLOSING_POLL: Duration = Duration::from_millis(100);

pub(super) struct Awaited {
    browsers: BTreeMap<i64, Browser>,
    before: BTreeSet<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Browser {
    app: String,
    bundle_id: String,
    start: Start,
}

impl Awaited {
    pub(super) async fn before(
        client: &Client,
        verified: &Verified,
        running: &AppList,
        bundle_id: Option<&str>,
        own_window: bool,
    ) -> Option<Self> {
        let browsers = browsers(running, bundle_id)?;
        let shown = client
            .windows_in(Some(verified), false, WINDOW_LOOKUP)
            .await
            .ok()?;
        if !own_window && shown.windows.iter().any(|window| of(&browsers, window)) {
            return None;
        }
        let all = client.all_windows(verified).await.ok()?;
        Some(Self {
            browsers,
            before: all.windows.iter().map(|window| window.number).collect(),
        })
    }

    pub(super) async fn opened(
        self,
        client: &Client,
        verified: &Verified,
    ) -> Option<BrowserWindow> {
        let started = Instant::now();
        let mut last = None;
        while started.elapsed() < NEW_WINDOW_WAIT && !client.controller.gives_way() {
            tokio::time::sleep(SETTLED).await;
            let shown = client
                .windows_in(Some(verified), false, WINDOW_LOOKUP)
                .await
                .ok()?;
            let only = self.only_new(&shown, verified.session().epoch.security_session_id);
            if only.is_some() && only == last {
                return only;
            }
            last = only;
        }
        None
    }

    fn only_new(&self, shown: &Shown, security_session_id: u64) -> Option<BrowserWindow> {
        let mut new = shown
            .windows
            .iter()
            .filter(|window| of(&self.browsers, window) && !self.before.contains(&window.number));
        let (window, None) = (new.next()?, new.next()) else {
            return None;
        };
        let browser = self.browsers.get(&window.pid)?;
        (shown.starts.get(&window.pid) == Some(&browser.start)).then(|| BrowserWindow {
            app: browser.app.clone(),
            bundle_id: browser.bundle_id.clone(),
            pid: window.pid,
            start: browser.start,
            security_session_id,
            number: window.number,
        })
    }
}

fn of(browsers: &BTreeMap<i64, Browser>, window: &Window) -> bool {
    window.layer == 0 && window.alpha > 0.0 && browsers.contains_key(&window.pid)
}

fn browsers(running: &AppList, named: Option<&str>) -> Option<BTreeMap<i64, Browser>> {
    let starts = running.starts().ok()?;
    let browsers: BTreeMap<i64, Browser> = running
        .rows()
        .iter()
        .filter_map(|row| {
            let bundle_id = row.bundle_id().filter(|id| {
                OWN_WINDOW_BROWSERS
                    .iter()
                    .chain(&OTHER_BROWSERS)
                    .any(|known| known == id)
                    && named.is_none_or(|named| named == *id)
            })?;
            let pid = i64::try_from(row.pid()).ok()?;
            let browser = Browser {
                app: row.name()?.to_owned(),
                bundle_id: bundle_id.to_owned(),
                start: *starts.get(&pid)?,
            };
            Some((pid, browser))
        })
        .collect();
    (!browsers.is_empty()).then_some(browsers)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Standing {
    Gone,
    Hidden,
    Shown,
}

impl BrowserWindow {
    fn listed(&self, shown: &Shown) -> Result<bool> {
        if !shown
            .windows
            .iter()
            .any(|window| window.number == self.number && window.pid == self.pid)
        {
            return Ok(false);
        }
        shown
            .starts
            .get(&self.pid)
            .map(|start| *start == self.start)
            .ok_or_else(|| {
                Error::new(
                    Code::Windows,
                    "Backstage could not tell whose window that is",
                )
            })
    }
}

pub(crate) async fn window_stands(client: &Client, window: &BrowserWindow) -> Result<Standing> {
    let verified = client.verify().await?;
    if verified.session().epoch.security_session_id != window.security_session_id
        || !window.listed(&client.all_windows(&verified).await?)?
    {
        return Ok(Standing::Gone);
    }
    let shown = client
        .windows_in(Some(&verified), false, WINDOW_LOOKUP)
        .await?;
    Ok(if window.listed(&shown)? {
        Standing::Shown
    } else {
        Standing::Hidden
    })
}

pub(crate) async fn close_window(
    client: &Client,
    ownership: &Ownership,
    window: &BrowserWindow,
) -> Result<bool> {
    let verified = client.verify().await?;
    let shown = client
        .windows_in(Some(&verified), false, WINDOW_LOOKUP)
        .await?;
    if verified.session().epoch.security_session_id != window.security_session_id
        || !window.listed(&shown)?
    {
        return Err(Error::new(
            Code::Windows,
            "The window changed while Backstage was about to close it",
        ));
    }
    let pid = i32::try_from(window.pid).map_err(|_| {
        Error::new(
            Code::State,
            "The record of that window names no process there can be",
        )
    })?;
    let expect = Expect::from_instance(Instance::new(pid, window.start))?;
    let scanned = Scanned::from_reply(client.look_at(&verified, &expect).await?)?;
    let look = scanned.look;
    let button = scanned
        .in_window(&shown.windows, window.pid, window.number)
        .ok()
        .and_then(|scanned| {
            let mut buttons = scanned
                .elements
                .into_iter()
                .filter(|element| element.subrole.as_deref() == Some("AXCloseButton"));
            buttons.next().filter(|_| buttons.next().is_none())
        });
    let Some((look, button)) = look.zip(button) else {
        return Ok(false);
    };
    let reference = Reference {
        look,
        index: button.index,
    };
    let actions = json!([{"type": "press", "ref": reference}]);
    let pressed = client
        .input_owned(
            ownership,
            Batch::decode(&actions),
            Some((&verified.session().epoch, Instant::now())),
            Some(expect.in_window(window.number)?),
        )
        .await
        .and_then(|reply| {
            if reply["ok"] == true {
                return Ok(());
            }
            Err(Error::refused(
                Code::of_reply(&reply, Code::Input),
                &reply,
                "The helper refused to press the window's close button",
            ))
        });
    match pressed {
        Err(error) if !error.uncertain && left_open(error.code) => return Ok(false),
        pressed => pressed?,
    }

    let started = Instant::now();
    loop {
        let shown = client
            .windows_in(Some(&verified), false, WINDOW_LOOKUP)
            .await?;
        if !window.listed(&shown)? {
            return Ok(true);
        }
        if started.elapsed() >= CLOSING {
            return Ok(false);
        }
        tokio::time::sleep(CLOSING_POLL).await;
    }
}

fn left_open(code: Code) -> bool {
    matches!(
        code,
        Code::FocusChanged | Code::Elements | Code::Input | Code::WaitingForPerson | Code::Denied
    )
}

#[cfg(test)]
#[path = "browser_window_tests.rs"]
mod tests;
