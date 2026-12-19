use super::launch::{NEW_WINDOW_WAIT, OWN_WINDOW_BROWSERS};
use crate::{
    client::{AppList, Client, Verified, WINDOW_LOOKUP},
    task::BrowserWindow,
};
use backstage_core::{
    process::Start,
    screen::windows::{Shown, Window},
};
use std::{
    collections::{BTreeMap, BTreeSet},
    time::{Duration, Instant},
};

const OTHER_BROWSERS: [&str; 2] = ["com.apple.Safari", "org.mozilla.firefox"];
const SETTLED: Duration = Duration::from_millis(500);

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

#[cfg(test)]
#[path = "new_window_tests.rs"]
mod tests;
