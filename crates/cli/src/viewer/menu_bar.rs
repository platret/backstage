use super::MENUBAR_RECORD;
use backstage_core::{
    config::tilde,
    error::{Code, Error, Result, advice::MENUBAR_RUNNING},
    files,
    process::{self, Info, Instance},
};
use serde::{Deserialize, Serialize};
use std::{io::ErrorKind, path::Path};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MenuBar {
    pub(crate) url: String,
    pub(crate) process: Instance,
    pub(crate) started_at: String,
}

#[derive(Debug)]
pub(crate) enum Presence {
    Absent,
    Alive(MenuBar),
    Unknown(Error),
}

pub(crate) fn menu_bar(output: &Path) -> Presence {
    described(output, process::info)
}

fn described(output: &Path, info: impl FnOnce(i32) -> Result<Option<Info>>) -> Presence {
    let path = output.join(MENUBAR_RECORD);
    let unreadable = || {
        Error::new(
            Code::Menubar,
            format!("The menu bar's record, {}, can't be read", tilde(&path)),
        )
    };
    let bytes = match std::fs::read(&path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == ErrorKind::NotFound => return Presence::Absent,
        Err(error) => return Presence::Unknown(unreadable().with_source(error)),
    };
    let bar: MenuBar = match serde_json::from_slice(&bytes) {
        Ok(bar) => bar,
        Err(error) => return Presence::Unknown(unreadable().with_source(error)),
    };
    if bar.port().is_none() {
        return Presence::Unknown(unreadable());
    }
    match info(bar.process.pid) {
        Ok(Some(found))
            if !found.zombie
                && found.instance == bar.process
                && found.owned_by(nix::unistd::getuid().as_raw()) =>
        {
            Presence::Alive(bar)
        }
        Ok(_) => Presence::Absent,
        Err(error) => Presence::Unknown(
            Error::new(
                Code::Menubar,
                "Backstage could not tell whether the menu bar runs",
            )
            .with_source(error),
        ),
    }
}

impl Presence {
    pub(crate) fn alive(self) -> Option<MenuBar> {
        match self {
            Self::Alive(bar) => Some(bar),
            Self::Absent | Self::Unknown(_) => None,
        }
    }
}

impl MenuBar {
    pub(crate) fn here(url: &str) -> Result<Self> {
        Ok(Self {
            url: url.to_owned(),
            process: Instance::current()
                .ok_or_else(|| Error::new(Code::Menubar, "macOS did not describe this process"))?,
            started_at: backstage_core::time::timestamp().to_string(),
        })
    }

    pub(crate) fn port(&self) -> Option<u16> {
        self.url
            .strip_prefix("http://127.0.0.1:")?
            .split('/')
            .next()?
            .parse()
            .ok()
    }

    pub(crate) fn serves(self, port: Option<u16>) -> Result<Self> {
        if port.is_none() || self.port() == port {
            return Ok(self);
        }
        Err(Error::new(
            Code::Menubar,
            format!(
                "The menu bar already runs as process {} on port {}",
                self.process.pid,
                self.port().unwrap_or_default()
            ),
        )
        .with("next", serde_json::json!(MENUBAR_RUNNING)))
    }

    pub(crate) fn save(&self, output: &Path) -> Result<()> {
        files::save_private(
            &output.join(MENUBAR_RECORD),
            &serde_json::to_vec_pretty(self)?,
        )
    }

    pub(crate) fn forget(&self, output: &Path) {
        if menu_bar(output).alive().as_ref() == Some(self) {
            let _ = std::fs::remove_file(output.join(MENUBAR_RECORD));
        }
    }
}

#[cfg(test)]
#[path = "menu_bar_tests.rs"]
mod tests;
