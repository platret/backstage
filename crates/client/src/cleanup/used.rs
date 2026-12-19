use super::receipt::Reason;
use crate::{
    activity_log::{Op, Row},
    host_session::Key,
    task::BrowserWindow,
};
use backstage_core::{
    error::Result,
    files::{read_up_to, try_open_plain, write_atomic},
    name::same_text,
    time::now_ms,
};
use std::{collections::HashSet, path::Path};

const OPENS: [&str; 2] = ["open", "open-link"];
pub(super) const PERSON_CONTROL: &str = "person-control.json";

pub fn note_person_control(output: &Path) -> Result<()> {
    write_atomic(
        &output.join(PERSON_CONTROL),
        now_ms().to_string().as_bytes(),
        0o600,
    )
}

pub(super) fn person_controlled(output: &Path, since: u64) -> Option<bool> {
    let Some(file) = try_open_plain(&output.join(PERSON_CONTROL)).ok()? else {
        return Some(false);
    };
    let at: u64 = serde_json::from_slice(&read_up_to(file, 32).ok()?).ok()?;
    Some(at >= since)
}

pub(super) fn used(rows: &[Row], window: &BrowserWindow, session: &Key) -> Option<Reason> {
    let commands_elsewhere: HashSet<&str> = rows
        .iter()
        .filter(|row| elsewhere(row, window))
        .filter_map(|row| row.command.as_deref())
        .collect();
    let mut by_another_session = None;
    for row in rows {
        let named = row.window == Some(window.number);
        if !named
            && (elsewhere(row, window)
                || row
                    .command
                    .as_deref()
                    .is_some_and(|command| commands_elsewhere.contains(command)))
        {
            continue;
        }
        if !acted(row) {
            continue;
        }
        if row.actor() == "viewer" {
            return Some(Reason::PersonUsed);
        }
        if row.session.as_deref() != Some(session.as_str()) {
            by_another_session = Some(Reason::SessionUsed);
        }
    }
    by_another_session
}

fn acted(row: &Row) -> bool {
    row.is(&Op::Input)
        || (row.is(&Op::Run)
            && row
                .verb
                .as_deref()
                .is_some_and(|verb| OPENS.contains(&verb)))
}

fn elsewhere(row: &Row, window: &BrowserWindow) -> bool {
    if let Some(number) = row.window {
        return number != window.number;
    }
    match (&row.bundle_id, &row.app) {
        (Some(id), _) => *id != window.bundle_id,
        (None, Some(app)) => !same_text(app, &window.app),
        (None, None) => false,
    }
}

#[cfg(test)]
#[path = "used_tests.rs"]
mod tests;
