//! The onboarding step that is the person's own preference, whatever
//! desktop Backstage uses: opening the menu bar at login. Setting up the
//! desktop itself is its kind's.
use backstage_client::setup::executor::problem;
use backstage_core::{config, error::Result};
use serde_json::Value;
use std::path::Path;

/// Open the menu bar at login, or not, as the person chose. As with `backstage
/// init`, only for the default settings, the ones the login item uses.
///
/// # Errors
///
/// Returns configuration, helper-identity or login-item update failures.
pub fn login(config_path: &Path, on: bool) -> Result<Value> {
    let default = || {
        config::installed_path()
            .is_ok_and(|default| backstage_agents::same_place(&default, config_path))
    };

    if on && !default() {
        return Err(problem(format!(
            "Open at Login uses the default settings; start the menu bar with backstage menubar \
             --config {}",
            config_path.display()
        )));
    }

    crate::menubar::set_login(if on {
        crate::menubar::Login::On
    } else {
        crate::menubar::Login::Off
    })
}
