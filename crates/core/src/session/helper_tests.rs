use super::{Answer, Facts, Setup, State};

const SETUPS: [Setup; 5] = [
    Setup::NotChosen,
    Setup::Asked,
    Setup::Allowed,
    Setup::Installed,
    Setup::Finished,
];
const SIGNED_IN: [Option<bool>; 3] = [Some(true), Some(false), None];

fn seen(permitted: bool, on_screen: bool, ready: bool) -> Answer {
    Answer::Seen {
        permitted,
        on_screen,
        ready,
    }
}

fn state(setup: Setup, answer: Answer, signed_in: Option<bool>, uncertain: bool) -> State {
    Facts {
        setup,
        answer,
        signed_in,
        uncertain,
    }
    .state()
}

#[test]
fn a_silent_helper_is_where_its_setup_and_its_login_leave_it() {
    let unfinished = [
        (Setup::NotChosen, State::NotChosen),
        (Setup::Asked, State::Asked),
        (Setup::Allowed, State::Allowed),
        (Setup::Installed, State::Installed),
    ];
    for answer in [Answer::Silent, Answer::Unreachable] {
        for (setup, expected) in unfinished {
            for signed_in in SIGNED_IN {
                assert_eq!(state(setup, answer, signed_in, false), expected);
                assert_eq!(
                    state(setup, answer, signed_in, true),
                    State::UnknownOutcome,
                    "{setup:?}"
                );
            }
        }
    }
    for (signed_in, uncertain, expected) in [
        (Some(false), false, State::LoggedOut),
        (Some(false), true, State::LoggedOut),
        (Some(true), false, State::Starting),
        (Some(true), true, State::UnknownOutcome),
        (None, false, State::UnknownOutcome),
        (None, true, State::UnknownOutcome),
    ] {
        assert_eq!(
            state(Setup::Finished, Answer::Silent, signed_in, uncertain),
            expected,
            "{signed_in:?} {uncertain}"
        );
    }
    for signed_in in SIGNED_IN {
        for uncertain in [false, true] {
            assert_eq!(
                state(Setup::Finished, Answer::Unreachable, signed_in, uncertain),
                State::UnknownOutcome,
                "a helper this shell may not reach is never called logged out or starting"
            );
        }
    }
}

#[test]
fn an_answering_helper_is_what_it_reports() {
    for signed_in in SIGNED_IN {
        for uncertain in [false, true] {
            for setup in SETUPS {
                for on_screen in [false, true] {
                    for ready in [false, true] {
                        assert_eq!(
                            state(setup, seen(false, on_screen, ready), signed_in, uncertain),
                            State::NeedsPermissions
                        );
                    }
                }
                for ready in [false, true] {
                    assert_eq!(
                        state(setup, seen(true, true, ready), signed_in, uncertain),
                        State::OnScreen
                    );
                }
            }
            assert_eq!(
                state(
                    Setup::Finished,
                    seen(true, false, true),
                    signed_in,
                    uncertain
                ),
                State::Ready
            );
        }
        assert_eq!(
            state(Setup::Finished, seen(true, false, false), signed_in, false),
            State::Starting
        );
        assert_eq!(
            state(Setup::Finished, seen(true, false, false), signed_in, true),
            State::UnknownOutcome
        );
        for setup in SETUPS.into_iter().filter(|setup| *setup < Setup::Finished) {
            for ready in [false, true] {
                assert_eq!(
                    state(setup, seen(true, false, ready), signed_in, false),
                    State::Installed,
                    "it works, but setup has not checked it"
                );
                assert_eq!(
                    state(setup, seen(true, false, ready), signed_in, true),
                    State::UnknownOutcome
                );
            }
        }
    }
}
