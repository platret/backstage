use super::*;
use std::{os::unix::fs::PermissionsExt, path::Path};

const STATES: [Stop; 4] = [Stop::Running, Stop::Stopping, Stop::Stopped, Stop::Resuming];

#[test]
fn every_state_answers_every_event() {
    use Stop::{Resuming, Running, Stopped, Stopping};
    let table = [
        (StopEvent::Stop, [Stopping; 4]),
        (
            StopEvent::HelperStopped,
            [Running, Stopped, Stopped, Resuming],
        ),
        (StopEvent::Resume, [Running, Resuming, Resuming, Resuming]),
        (
            StopEvent::HelperResumed,
            [Running, Stopping, Stopped, Running],
        ),
        (
            StopEvent::ResumeFailed,
            [Running, Stopping, Stopped, Stopping],
        ),
    ];
    for (event, expected) in table {
        for (before, after) in STATES.into_iter().zip(expected) {
            assert_eq!(before.after(event), after, "{before:?} {event:?}");
        }
    }
    assert_eq!(STATES.map(Stop::holds), [false, true, true, true]);
}

fn controller(directory: &Path) -> Controller {
    Controller::at(505, directory)
}

#[test]
fn each_state_is_kept_for_the_next_process() {
    let dir = tempfile::tempdir().unwrap();
    for (event, kept) in [
        (StopEvent::HelperStopped, Stop::Running),
        (StopEvent::Stop, Stop::Stopping),
        (StopEvent::HelperStopped, Stop::Stopped),
        (StopEvent::Resume, Stop::Resuming),
        (StopEvent::ResumeFailed, Stop::Stopping),
        (StopEvent::Resume, Stop::Resuming),
        (StopEvent::HelperResumed, Stop::Running),
    ] {
        assert_eq!(controller(dir.path()).advance_stop(event).unwrap(), kept);
        assert_eq!(controller(dir.path()).stop_state(), kept);
        assert_eq!(controller(dir.path()).stop_noted(), kept.holds());
    }
}

#[test]
fn a_stop_during_a_resume_wins() {
    let dir = tempfile::tempdir().unwrap();
    let controller = controller(dir.path());
    controller.advance_stop(StopEvent::Stop).unwrap();
    controller.advance_stop(StopEvent::Resume).unwrap();
    controller.advance_stop(StopEvent::Stop).unwrap();
    assert_eq!(
        controller.advance_stop(StopEvent::HelperResumed).unwrap(),
        Stop::Stopping
    );
}

#[test]
fn a_note_cut_short_or_unknown_is_a_stop_the_helper_must_hear_of() {
    let dir = tempfile::tempdir().unwrap();
    let controller = controller(dir.path());
    for text in ["", "stop", "\u{0}\u{1}", "running"] {
        fs::write(&controller.stopped, text).unwrap();
        assert_eq!(controller.stop_state(), Stop::Stopping, "{text:?}");
    }
}

#[test]
fn a_stop_needs_no_lock_but_lifting_it_does() {
    let dir = tempfile::tempdir().unwrap();
    let controller = controller(dir.path());
    let held = open_lock(&controller.stopped.with_extension("stop.lock")).unwrap();
    lock_within(&held, Lock::Exclusive, Duration::ZERO).unwrap();

    assert_eq!(
        controller.advance_stop(StopEvent::Stop).unwrap(),
        Stop::Stopping
    );
    assert!(controller.advance_stop(StopEvent::Resume).is_err());
    assert_eq!(controller.stop_state(), Stop::Stopping);
}

#[test]
fn a_stop_that_cannot_be_saved_says_so_unless_one_already_holds() {
    let dir = tempfile::tempdir().unwrap();
    let controller = controller(dir.path());
    let mode = |mode| fs::set_permissions(dir.path(), fs::Permissions::from_mode(mode)).unwrap();

    mode(0o500);
    let refused = controller.advance_stop(StopEvent::Stop);
    mode(0o700);
    assert!(refused.is_err());
    assert_eq!(controller.stop_state(), Stop::Running);

    controller.note_stop(true).unwrap();
    fs::set_permissions(&controller.stopped, fs::Permissions::from_mode(0o400)).unwrap();
    assert!(controller.advance_stop(StopEvent::Stop).is_ok());
    assert_eq!(controller.stop_state(), Stop::Stopped);
}
