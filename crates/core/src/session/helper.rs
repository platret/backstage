use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Setup {
    NotChosen,
    Asked,
    Allowed,
    Installed,
    Finished,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    Silent,
    Unreachable,
    Seen {
        permitted: bool,
        on_screen: bool,
        ready: bool,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Facts {
    pub setup: Setup,
    pub answer: Answer,
    pub signed_in: Option<bool>,
    pub uncertain: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum State {
    NotChosen,
    Asked,
    Allowed,
    Installed,
    NeedsPermissions,
    LoggedOut,
    Starting,
    OnScreen,
    Ready,
    UnknownOutcome,
}

impl Facts {
    pub fn state(self) -> State {
        match (self.setup, self.answer) {
            (
                _,
                Answer::Seen {
                    permitted: false, ..
                },
            ) => State::NeedsPermissions,
            (
                _,
                Answer::Seen {
                    on_screen: true, ..
                },
            ) => State::OnScreen,
            (Setup::Finished, Answer::Seen { ready: true, .. }) => State::Ready,
            (Setup::Finished, Answer::Silent) if self.signed_in == Some(false) => State::LoggedOut,
            _ if self.uncertain => State::UnknownOutcome,
            (Setup::Finished, Answer::Seen { ready: false, .. }) => State::Starting,
            (_, Answer::Seen { .. }) => State::Installed,
            (Setup::NotChosen, _) => State::NotChosen,
            (Setup::Asked, _) => State::Asked,
            (Setup::Allowed, _) => State::Allowed,
            (Setup::Installed, _) => State::Installed,
            (Setup::Finished, Answer::Silent) if self.signed_in == Some(true) => State::Starting,
            (Setup::Finished, Answer::Silent | Answer::Unreachable) => State::UnknownOutcome,
        }
    }
}

#[cfg(test)]
#[path = "helper_tests.rs"]
mod tests;
