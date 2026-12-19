use super::*;
use std::{cell::Cell, cell::RefCell, os::unix::net::UnixListener};

#[test]
fn every_state_answers_every_event() {
    use {Event as E, State as S};
    for (state, listening, closed, refused, start_failed) in [
        (S::Fine, S::Fine, S::Fine, S::Suspect, S::Unstarted),
        (S::Suspect, S::Fine, S::Fine, S::Died, S::Unstarted),
        (S::Died, S::Fine, S::Fine, S::Died, S::Unstarted),
        (
            S::Unstarted,
            S::Fine,
            S::Unstarted,
            S::Unstarted,
            S::Unstarted,
        ),
    ] {
        for (event, next) in [
            (E::Listening, listening),
            (E::Closed, closed),
            (E::Refused, refused),
            (E::StartFailed, start_failed),
        ] {
            assert_eq!(state.next(event), next, "{state:?} on {event:?}");
        }
    }
    assert_eq!(
        [S::Fine, S::Suspect, S::Died, S::Unstarted].map(S::needs_start),
        [false, false, true, true]
    );
}

struct Input {
    _directory: tempfile::TempDir,
    socket: PathBuf,
    listener: RefCell<Option<UnixListener>>,
    starts: Cell<usize>,
}

impl Input {
    fn running() -> Self {
        let directory = tempfile::tempdir().unwrap();
        let input = Self {
            socket: directory.path().join("input.sock"),
            _directory: directory,
            listener: RefCell::default(),
            starts: Cell::default(),
        };
        input.listen();
        input
    }

    fn listen(&self) {
        let _ = std::fs::remove_file(&self.socket);
        *self.listener.borrow_mut() = Some(UnixListener::bind(&self.socket).unwrap());
    }

    fn crash(&self) {
        self.listener.borrow_mut().take();
        while std::os::unix::net::UnixStream::connect(&self.socket).is_ok() {
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    fn end(&self) {
        self.crash();
        std::fs::remove_file(&self.socket).unwrap();
    }

    async fn keep(&self, off_screen: bool, seconds: u64, start: impl Fn()) -> usize {
        self.starts.set(0);
        let keeping = keep_running(
            self.socket.clone(),
            || off_screen,
            || {
                self.starts.set(self.starts.get() + 1);
                start();
                Ok(())
            },
        );
        assert!(
            tokio::time::timeout(Duration::from_secs(seconds), keeping)
                .await
                .is_err()
        );
        self.starts.get()
    }
}

#[tokio::test(start_paused = true)]
async fn a_crashed_input_service_is_started_again_once() {
    let input = Input::running();
    assert_eq!(input.keep(true, 60, || ()).await, 0);
    input.crash();
    assert_eq!(input.keep(true, 60, || input.listen()).await, 1);
}

#[tokio::test(start_paused = true)]
async fn an_input_service_that_was_shut_down_stays_down() {
    let input = Input::running();
    input.end();
    assert_eq!(input.keep(true, 60, || input.listen()).await, 0);
}

#[tokio::test(start_paused = true)]
async fn nothing_is_started_while_the_helper_is_on_the_screen() {
    let input = Input::running();
    input.crash();
    assert_eq!(input.keep(false, 60, || input.listen()).await, 0);
    assert_eq!(input.keep(true, 60, || input.listen()).await, 1);
}

#[tokio::test(start_paused = true)]
async fn an_input_service_that_keeps_failing_is_tried_three_times_in_ten_minutes() {
    let input = Input::running();
    input.crash();
    let removes_its_socket = || {
        let _ = std::fs::remove_file(&input.socket);
    };
    assert_eq!(input.keep(true, 500, removes_its_socket).await, 3);

    input.listen();
    input.crash();
    let crashes_again = || {
        input.listen();
        input.crash();
    };
    assert_eq!(input.keep(true, 500, crashes_again).await, 3);
    assert_eq!(input.keep(true, 700, crashes_again).await, 6);
}
