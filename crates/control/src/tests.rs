//! The controller's tests: the lock and waiting for it, the marker and the
//! claims, executor records and the viewer's lease. Commands agents started
//! with `run` and the labels beside the lock and the marker have their own.
mod commands;
mod notes;

use super::*;
use super::{
    busy::{busy_agent, busy_person},
    executor::{
        EXECUTOR_WRITING, Executor, executor_boot, executor_running, executor_running_with,
        executor_start, publish_executor_with, record_executor_with,
    },
    wait::poll_with,
};
use backstage_core::{error::Holder, files::token};
use fs2::FileExt;
use std::{
    fs::File,
    io::{Seek, SeekFrom, Write},
};

/// What agents and people read gives the default wait the code uses.
#[test]
fn the_documented_default_wait_is_the_one_used() {
    let said = format!("up to {} s", CONTROL_WAIT.as_secs());
    for (file, text) in [
        (
            "limits.md",
            include_str!("../../../agents/backstage/skills/backstage/references/limits.md"),
        ),
        (
            "troubleshooting.md",
            include_str!(
                "../../../agents/backstage/skills/backstage/references/troubleshooting.md"
            ),
        ),
        ("docs/cli.md", include_str!("../../../docs/cli.md")),
        (
            "docs/troubleshooting.md",
            include_str!("../../../docs/troubleshooting.md"),
        ),
        (
            "docs/architecture.md",
            include_str!("../../../docs/architecture.md"),
        ),
    ] {
        let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(text.contains(&said), "{file} does not say {said}");
    }
}

#[test]
fn dropping_ownership_releases_control_while_a_duplicate_descriptor_stays_open() {
    let directory = tempfile::tempdir().unwrap();
    let controller = Controller::at(505, directory.path());
    let ownership = controller.acquire_for_person(Beside::Commands).unwrap();
    let duplicate = ownership._lock.0.try_clone().unwrap();
    assert_eq!(controller.acquire(false).unwrap_err().code, "busy");

    drop(ownership);

    assert!(!controller.person.exists());
    let _next = controller.acquire(false).unwrap();
    assert!(duplicate.metadata().is_ok());
}

#[test]
fn a_privileged_executor_is_identified_and_keeps_recovery_excluded() {
    let dir = tempfile::tempdir().unwrap();
    let controller = Controller::at(505, dir.path());
    let pending = controller.quarantine().unwrap();
    let claims = ExecutorClaims::new(std::slice::from_ref(&pending)).unwrap();
    // launchd is a stable, root-owned process. Observe it only: this test
    // never dispatches privileged work or changes a real helper's state.
    let pid = nix::unistd::Pid::from_raw(1);
    record_executor(pid).unwrap();
    let live = pending.live.clone();
    let record = live.with_extension("executor.live");
    let executor: Executor = serde_json::from_slice(&fs::read(&record).unwrap()).unwrap();
    assert_eq!(executor.pid, 1);
    assert_eq!(executor.boot, executor_boot().unwrap());
    assert_eq!(executor.start, executor_start(1).unwrap());
    assert!(executor.start[0] > 0);
    drop(claims);
    drop(pending);
    assert!(live.exists(), "the executor outlives its caller's claim");
    assert!(executor_running(&File::open(record).unwrap()));
    let snapshot = controller
        .pending_snapshot_within(Duration::from_millis(50))
        .unwrap();
    assert_eq!((snapshot.total, snapshot.unresolved.len()), (1, 0));
    assert_eq!(
        controller.acquire(true).unwrap_err().code,
        "busy",
        "recovery stays excluded"
    );
}

#[test]
fn an_exited_executor_has_no_start_identity() {
    let mut child =
        backstage_core::spawn::spawn(&mut std::process::Command::new("/usr/bin/true")).unwrap();
    let pid = child.id() as i32;
    assert!(child.wait().unwrap().success());
    assert!(executor_start(pid).is_err());
}

#[test]
fn executor_claims_persist_the_pid_boot_and_process_start_before_dispatch() {
    let dir = tempfile::tempdir().unwrap();
    let controller = Controller::at(505, dir.path());
    let pending = controller.quarantine().unwrap();
    let _claims = ExecutorClaims::new(std::slice::from_ref(&pending)).unwrap();
    let pid = nix::unistd::getpid();
    record_executor_with(
        pid,
        || Ok("boot-session".into()),
        |observed| {
            assert_eq!(observed, pid.as_raw());
            Ok([300, 400])
        },
    )
    .unwrap();
    assert!(pending.names_own_file());
    let executor: Executor =
        serde_json::from_slice(&fs::read(pending.live.with_extension("executor.live")).unwrap())
            .unwrap();
    assert_eq!(executor.pid, pid.as_raw());
    assert_eq!(executor.boot, "boot-session");
    assert_eq!(executor.start, [300, 400]);
}

#[test]
fn a_reader_of_the_claim_file_sees_a_running_executor() {
    let dir = tempfile::tempdir().unwrap();
    let controller = Controller::at(505, dir.path());
    let pending = controller.quarantine().unwrap();
    let _claims = ExecutorClaims::new(std::slice::from_ref(&pending)).unwrap();
    record_executor_with(
        nix::unistd::getpid(),
        || Ok("boot-session".into()),
        |_| Ok([300, 400]),
    )
    .unwrap();
    assert!(executor_running_with(
        &File::open(&pending.live).unwrap(),
        || Ok("boot-session".into()),
        |_| Ok([300, 400]),
    ));
}

#[test]
fn a_reused_executor_pid_is_not_alive_on_a_different_boot_or_start_time() {
    let mut file = tempfile::tempfile().unwrap();
    let executor = Executor {
        pid: nix::unistd::getpid().as_raw(),
        boot: "boot-session".into(),
        start: [300, 400],
    };
    file.write_all(&serde_json::to_vec(&executor).unwrap())
        .unwrap();
    assert!(executor_running_with(
        &file,
        || Ok(executor.boot.clone()),
        |pid| {
            assert_eq!(pid, executor.pid);
            Ok(executor.start)
        }
    ));
    for changed in ["boot", "start"] {
        let mut boot = executor.boot.clone();
        let mut start = executor.start;
        match changed {
            "boot" => boot.push('2'),
            _ => start[1] += 1,
        }
        assert!(
            !executor_running_with(
                &file,
                || Ok(boot),
                |pid| {
                    assert_eq!(pid, executor.pid);
                    Ok(start)
                }
            ),
            "different {changed}"
        );
    }
    assert!(
        executor_running_with(
            &file,
            || Err(Error::new(Code::State, "unreadable boot")),
            |_| Err(Error::new(Code::State, "unreadable process")),
        ),
        "unreadable observations do not release a live executor"
    );
    assert!(executor_running_with(
        &file,
        || Err(Error::new(Code::State, "unreadable boot")),
        |_| Ok([0, 0]),
    ));
    assert!(executor_running_with(
        &file,
        || Ok("different boot".into()),
        |_| Err(Error::new(Code::State, "unreadable process")),
    ));
}

#[test]
fn a_clock_change_does_not_release_a_surviving_executor() {
    let dir = tempfile::tempdir().unwrap();
    let controller = Controller::at(505, dir.path());
    let pending = controller.quarantine().unwrap();
    let _claims = ExecutorClaims::new(std::slice::from_ref(&pending)).unwrap();
    let boottime = std::cell::Cell::new(100);
    let read = |name: &std::ffi::CStr| match name.to_bytes() {
        b"kern.bootsessionuuid" => Ok("same-boot-session".into()),
        b"kern.boottime" => Ok(boottime.get().to_string()),
        _ => panic!("unexpected sysctl"),
    };
    record_executor_with(
        nix::unistd::getpid(),
        || read(c"kern.bootsessionuuid"),
        |_| Ok([300, 400]),
    )
    .unwrap();
    boottime.set(200);
    assert!(executor_running_with(
        &File::open(pending.live.with_extension("executor.live")).unwrap(),
        || read(c"kern.bootsessionuuid"),
        |_| Ok([300, 400]),
    ));
}

#[test]
fn unreadable_executor_records_do_not_release_a_live_process() {
    let mut file = tempfile::tempfile().unwrap();
    for record in [nix::unistd::getpid().to_string(), "{".into(), "-1".into()] {
        file.set_len(0).unwrap();
        file.seek(SeekFrom::Start(0)).unwrap();
        file.write_all(record.as_bytes()).unwrap();
        assert!(executor_running(&file));
    }
}

#[test]
fn an_exited_executor_releases_its_claim_when_its_identity_is_unavailable() {
    let mut child =
        backstage_core::spawn::spawn(&mut std::process::Command::new("/usr/bin/true")).unwrap();
    let pid = child.id() as i32;
    assert!(child.wait().unwrap().success());
    let mut file = tempfile::tempfile().unwrap();
    let executor = Executor {
        pid,
        boot: "boot-session".into(),
        start: [300, 400],
    };
    file.write_all(&serde_json::to_vec(&executor).unwrap())
        .unwrap();
    assert!(!executor_running_with(
        &file,
        || Err(Error::new(Code::State, "unreadable boot")),
        |_| Err(Error::new(Code::State, "process no longer exists")),
    ));
}

#[test]
fn a_partial_executor_record_does_not_block_recovery_after_its_executor_and_boot_are_gone() {
    let dir = tempfile::tempdir().unwrap();
    let controller = Controller::at(505, dir.path());
    let pending = controller.quarantine().unwrap();
    let generation = pending.to_string();
    let live = pending.live.clone();
    let mut child =
        backstage_core::spawn::spawn(&mut std::process::Command::new("/usr/bin/true")).unwrap();
    let pid = child.id() as i32;
    assert!(child.wait().unwrap().success());
    let record = serde_json::to_vec(&Executor {
        pid,
        boot: "previous-boot-session".into(),
        start: [300, 400],
    })
    .unwrap();
    publish_executor_with(&live, &record, |file, record| file.write_all(record)).unwrap();
    assert!(
        publish_executor_with(&live, &record, |file, record| {
            file.write_all(&record[..record.len() / 2])?;
            file.sync_all()?;
            Err(std::io::Error::other("interrupted write"))
        })
        .is_err()
    );
    FileExt::unlock(&pending.lock.0).unwrap();

    assert_eq!(controller.pending().unwrap(), vec![generation]);
    assert!(live.exists());
    let leftover = live.with_extension(format!("{EXECUTOR_WRITING}{}", token()));
    fs::write(&leftover, &record[..record.len() / 2]).unwrap();
    let _ownership = controller.acquire(true).unwrap();
    controller.clear().unwrap();
    assert!(controller.pending().unwrap().is_empty());
    assert!(!live.exists());
    assert!(!live.with_extension("executor.live").exists());
    assert!(!leftover.exists(), "a killed writer's record is swept");
}

#[test]
fn interrupted_claim_cleanup_leaves_recovery_unblocked_despite_a_malformed_record() {
    let dir = tempfile::tempdir().unwrap();
    let controller = Controller::at(505, dir.path());
    let pending = controller.quarantine().unwrap();
    let generation = pending.to_string();
    let live = pending.live.clone();
    let sidecar = live.with_extension("executor.live");
    let mut child =
        backstage_core::spawn::spawn(&mut std::process::Command::new("/usr/bin/true")).unwrap();
    let pid = child.id() as i32;
    assert!(child.wait().unwrap().success());
    let record = serde_json::to_vec(&Executor {
        pid,
        boot: "previous-boot-session".into(),
        start: [300, 400],
    })
    .unwrap();
    fs::write(&live, b"{").unwrap();
    fs::write(&sidecar, &record).unwrap();

    faults::interrupt_claim_removal();
    assert!(std::panic::catch_unwind(|| drop(pending)).is_err());

    assert!(!live.exists());
    assert_eq!(fs::read(&sidecar).unwrap(), record);
    assert_eq!(
        controller.pending().unwrap(),
        std::slice::from_ref(&generation)
    );
    assert_eq!(controller.unresolved().unwrap(), [generation]);
    let ownership = controller.acquire(true).unwrap();
    controller.clear().unwrap();
    assert!(controller.pending().unwrap().is_empty());
    assert!(sidecar.exists());
    drop(ownership);
    assert!(controller.acquire(false).is_ok());
}

#[test]
fn a_partial_executor_record_keeps_a_possibly_live_executor_pending() {
    let dir = tempfile::tempdir().unwrap();
    let controller = Controller::at(505, dir.path());
    let pending = controller.quarantine().unwrap();
    let generation = pending.to_string();
    let live = pending.live.clone();
    let record = nix::unistd::getpid().to_string().into_bytes();
    fs::write(&live, &record).unwrap();
    let next = serde_json::to_vec(&Executor {
        pid: nix::unistd::getpid().as_raw(),
        boot: "boot-session".into(),
        start: [300, 400],
    })
    .unwrap();
    assert!(
        publish_executor_with(&live, &next, |file, record| {
            file.write_all(&record[..record.len() / 2])?;
            file.sync_all()?;
            Err(std::io::Error::other("interrupted write"))
        })
        .is_err()
    );
    assert!(pending.names_own_file());
    drop(pending);

    assert_eq!(controller.acquire(true).unwrap_err().code, "busy");
    controller.clear().unwrap();
    assert_eq!(controller.pending().unwrap(), vec![generation]);
    assert!(live.exists());
    assert_eq!(fs::read(live).unwrap(), record);
}

/// Checking that the lock can be kept creates its directory, leaves no
/// file behind and never touches the lock; a place that cannot be
/// written says so.
#[test]
fn writable_leaves_the_directory_as_it_found_it() {
    let directory = tempfile::tempdir().unwrap();
    let controller = Controller::at(505, &directory.path().join("Backstage"));
    controller.writable().unwrap();

    assert_eq!(fs::read_dir(&controller.directory).unwrap().count(), 0);
    controller.acquire(true).unwrap();

    let unwritable = Controller::at(505, Path::new("/dev/null/Backstage"));
    assert_eq!(unwritable.writable().unwrap_err().code, "io");
}

#[test]
fn a_state_folder_that_is_a_link_is_refused_before_any_lock_or_record() {
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("elsewhere");
    fs::create_dir(&target).unwrap();
    let link = dir.path().join("Backstage");
    std::os::unix::fs::symlink(&target, &link).unwrap();
    let controller = Controller::at(505, &link);

    assert_eq!(controller.acquire(true).unwrap_err().code, "state");
    assert_eq!(controller.quarantine().unwrap_err().code, "state");
    assert_eq!(controller.pending().unwrap_err().code, "state");
    assert_eq!(controller.writable().unwrap_err().code, "state");
    assert_eq!(controller.note_stop(false).unwrap_err().code, "state");
    assert_eq!(controller.note_stop(true).unwrap_err().code, "state");
    assert_eq!(
        fs::read_dir(&target).unwrap().count(),
        0,
        "nothing kept through the link"
    );
}

#[test]
fn recovery_never_settles_a_mutation_still_being_carried_out() {
    let dir = tempfile::tempdir().unwrap();
    let controller = Controller::at(505, &dir.path().join("Backstage"));
    let lost = controller.quarantine().unwrap();
    drop(lost);
    let running = controller.quarantine().unwrap();

    assert_eq!(controller.acquire(true).unwrap_err().code, "busy");

    // Recovery from another process, while the run goes on.
    Controller::at(505, &dir.path().join("Backstage"))
        .clear()
        .unwrap();
    assert_eq!(
        controller.pending().unwrap(),
        [running.generation().to_owned()]
    );
    assert!(controller.require_known().is_err());

    controller.clear_if(&running).unwrap();
    drop(running);
    assert!(controller.pending().unwrap().is_empty());
}

/// While the person holds control through a viewer, an agent finding
/// the controller busy is told to wait for them; once they let go, or
/// when the note outlived a viewer that ended, nobody is.
#[test]
fn an_agent_finding_the_person_in_control_is_told_to_wait_for_them() {
    if !backstage_core::test_support::isolated(
        "tests::an_agent_finding_the_person_in_control_is_told_to_wait_for_them",
    ) {
        return;
    }
    let directory = tempfile::tempdir().unwrap();
    let controller = Controller::at(505, &directory.path().join("Backstage"));

    let person = controller.acquire_for_person(Beside::Commands).unwrap();
    let refused = controller.acquire(false).err().unwrap();
    assert_eq!(refused.code, "busy");
    assert_eq!(refused.error, backstage_core::error::PERSON_HAS_CONTROL);
    assert_eq!(refused.holder, Some(Holder::Person));
    assert!(refused.details.get("waited").is_none(), "never waited");
    drop(person);
    assert!(
        !controller.person.exists(),
        "the note goes with the control"
    );

    let agent = controller.acquire(false).unwrap();
    let refused = controller.acquire(false).err().unwrap();
    assert_ne!(
        refused.error,
        backstage_core::error::PERSON_HAS_CONTROL,
        "another agent is not the person"
    );
    assert_eq!(refused.holder, Some(Holder::Agent));
    drop(agent);

    fs::write(&controller.person, b"").unwrap();
    drop(controller.acquire(false).unwrap());
    assert!(!controller.person.exists(), "a stale note is cleared");
}

/// `controller` given `wait`, and what its hook hears, in order.
fn watched(
    controller: &Controller,
    wait: Duration,
) -> (Controller, std::sync::mpsc::Receiver<WaitEvent>) {
    let (tell, events) = std::sync::mpsc::channel();
    let watched = controller.clone().waiting(wait).on_wait(move |event| {
        let _ = tell.send(event);
    });
    (watched, events)
}

/// The next thing a watched wait tells, within five seconds.
fn told(events: &std::sync::mpsc::Receiver<WaitEvent>) -> WaitEvent {
    events.recv_timeout(Duration::from_secs(5)).unwrap()
}

/// Acquire on another thread, answering with the acquisition result.
fn acquiring(controller: Controller, recovery: bool) -> std::thread::JoinHandle<Result<()>> {
    std::thread::spawn(move || controller.acquire(recovery).map(drop))
}

/// Another command, held until it is permitted to settle and exit.
fn holder(test: &str, directory: &Path) -> backstage_core::test_support::TestChild {
    backstage_core::test_support::TestChild::spawn(
        backstage_core::test_support::rerun(test)
            .arg("--nocapture")
            .env("BACKSTAGE_CONTROL_TEST_HOLDER", directory),
    )
}

fn hold_if_holder() {
    let Some(directory) = std::env::var_os("BACKSTAGE_CONTROL_TEST_HOLDER") else {
        return;
    };
    let directory = PathBuf::from(directory);
    let controller = Controller::at(505, &directory.join("state"));
    let ownership = controller.acquire(false).unwrap();
    let change = controller.quarantine().unwrap();
    backstage_core::test_support::message("ready");
    backstage_core::test_support::permitted("continue");
    controller.clear_if(&change).unwrap();
    drop(change);
    backstage_core::test_support::message("released");
    backstage_core::test_support::permitted("exit");
    drop(ownership);
    backstage_core::test_support::message("exit");
    std::process::exit(0);
}

#[test]
fn waiting_for_control_takes_the_lock_once_the_holder_lets_go() {
    if !backstage_core::test_support::isolated(
        "tests::waiting_for_control_takes_the_lock_once_the_holder_lets_go",
    ) {
        return;
    }
    let directory = tempfile::tempdir().unwrap();
    let controller = Controller::at(505, directory.path());
    let held = controller.acquire(false).unwrap();
    let (waiter, events) = watched(&controller, Duration::from_secs(60));
    let waiting = acquiring(waiter, false);

    assert_eq!(told(&events), WaitEvent::Began);
    assert!(!waiting.is_finished(), "the holder still has control");
    drop(held);
    assert_eq!(told(&events), WaitEvent::Ended);
    waiting.join().unwrap().unwrap();
}

#[test]
fn two_processes_that_change_the_helper_both_succeed_one_after_the_other() {
    const TEST: &str =
        "tests::two_processes_that_change_the_helper_both_succeed_one_after_the_other";
    hold_if_holder();
    if !backstage_core::test_support::isolated(TEST) {
        return;
    }
    let directory = tempfile::tempdir().unwrap();
    let controller = Controller::at(505, &directory.path().join("state"));
    let mut child = holder(TEST, directory.path());
    child.expect("ready");
    assert_eq!(controller.acquire(false).unwrap_err().code, "busy");

    let (waiter, events) = watched(&controller, Duration::from_secs(60));
    let waiting = acquiring(waiter, false);
    assert_eq!(told(&events), WaitEvent::Began);
    assert!(
        !waiting.is_finished(),
        "the successor is excluded until release"
    );
    assert_eq!(controller.pending().unwrap().len(), 1);
    child.permit("continue");
    child.expect("released");
    assert!(controller.pending().unwrap().is_empty());
    assert!(!waiting.is_finished(), "cleanup still holds exclusion");
    assert_eq!(controller.acquire(false).unwrap_err().code, "busy");
    child.permit("exit");
    child.expect("exit");
    assert!(child.wait().success());
    assert_eq!(told(&events), WaitEvent::Ended);
    waiting.join().unwrap().unwrap();
    let ownership = controller.acquire(false).unwrap();
    let change = controller.quarantine().unwrap();
    controller.clear_if(&change).unwrap();
    drop(change);
    drop(ownership);

    assert!(controller.pending().unwrap().is_empty());
}

#[test]
fn waiting_gives_up_with_busy_after_its_wait_and_says_how_long() {
    let directory = tempfile::tempdir().unwrap();
    let controller = Controller::at(505, directory.path());
    let _held = controller.acquire(false).unwrap();
    let (waiter, events) = watched(&controller, Duration::from_secs(1));
    let started = waiter.until.unwrap() - waiter.wait;
    let lock = backstage_core::files::open_lock(&controller.lock).unwrap();
    let refused = waiter
        .try_take(&lock, started, true, || started + waiter.wait)
        .unwrap_err();
    assert_eq!(refused.code, "busy");
    assert_eq!(refused.holder, Some(Holder::Agent));
    assert!(
        refused.error.contains("all of the 1 seconds"),
        "{}",
        refused.error
    );
    assert_eq!(refused.details["waited"], 1);
    assert_eq!(
        refused.details["next"],
        backstage_core::error::advice::WAITED
    );
    assert!(
        events.try_recv().is_err(),
        "a single try sends no wait notices"
    );
}

/// A wait that used all of its time ends a little short of it, after
/// what the command did first: it says as many seconds as its message.
#[test]
fn a_full_wait_says_the_seconds_its_message_does() {
    let refused = busy_agent(
        Some(Duration::from_millis(29_600)),
        Duration::from_secs(30),
        None,
    );
    assert_eq!(refused.details["waited"], 30);
    assert!(
        refused.error.contains("all of the 30 seconds"),
        "{}",
        refused.error
    );

    assert_eq!(
        busy_person(Some(Duration::from_millis(1_400))).details["waited"],
        1
    );
    assert_eq!(seconds(Duration::from_millis(499)), 0);
    assert_eq!(seconds(Duration::from_millis(500)), 1);
    assert_eq!(seconds(Duration::MAX), u64::MAX);
}

#[test]
fn one_wait_is_shared_by_every_acquire_of_a_command() {
    let directory = tempfile::tempdir().unwrap();
    let controller = Controller::at(505, directory.path());
    let _held = controller.acquire(false).unwrap();
    let waiter = controller.clone().waiting(Duration::from_secs(1));
    let deadline = waiter.until.unwrap();
    let started = deadline - waiter.wait;
    let lock = backstage_core::files::open_lock(&controller.lock).unwrap();
    for again in [waiter.clone(), waiter] {
        assert_eq!(
            again.remaining_at(deadline - Duration::from_nanos(1)),
            Duration::from_nanos(1)
        );
        assert!(
            !again
                .try_take(&lock, started, true, || deadline - Duration::from_nanos(1))
                .unwrap()
        );
        for now in [deadline, deadline + Duration::from_nanos(1)] {
            assert_eq!(again.remaining_at(now), Duration::ZERO);
            let refused = again.try_take(&lock, now, true, || now).unwrap_err();
            assert_eq!(refused.code, "busy");
            assert_eq!(refused.details["waited"], 0);
            assert_eq!(
                refused.details["next"],
                backstage_core::error::advice::WAITED
            );
        }
    }
}

#[test]
fn the_person_and_stop_keep_their_precedence_at_a_supplied_deadline() {
    let directory = tempfile::tempdir().unwrap();
    let controller = Controller::at(505, directory.path());
    let held = controller.acquire(false).unwrap();
    let waiter = controller
        .clone()
        .waiting(Duration::from_secs(1))
        .heeding_stop();
    let deadline = waiter.until.unwrap();
    let started = deadline - waiter.wait;
    let lock = backstage_core::files::open_lock(&controller.lock).unwrap();
    fs::write(&controller.person, b"").unwrap();
    controller.note_stop(true).unwrap();
    let refused = waiter
        .try_take(&lock, started, true, || deadline)
        .unwrap_err();
    assert_eq!(refused.holder, Some(Holder::Person));
    assert_eq!(refused.error, backstage_core::error::PERSON_HAS_CONTROL);
    assert_eq!(refused.details["waited"], 1);
    fs::remove_file(&controller.person).unwrap();
    assert_eq!(
        waiter
            .try_take(&lock, started, true, || deadline)
            .unwrap_err()
            .code,
        "stopped"
    );
    drop(held);
    assert_eq!(
        waiter
            .try_take(&lock, started, true, || deadline)
            .unwrap_err()
            .code,
        "stopped",
        "Stop also refuses a lock that was taken"
    );
    drop(lock);
    controller.note_stop(false).unwrap();
    fs::write(&controller.person, b"").unwrap();
    let lock = backstage_core::files::open_lock(&controller.lock).unwrap();
    assert!(
        waiter.try_take(&lock, started, true, || deadline).unwrap(),
        "a free lock wins over an expired allowance and a stale person note"
    );
}

#[test]
fn a_wait_of_zero_answers_busy_at_once() {
    if !backstage_core::test_support::isolated("tests::a_wait_of_zero_answers_busy_at_once") {
        return;
    }
    let directory = tempfile::tempdir().unwrap();
    let controller = Controller::at(505, directory.path());
    let _held = controller.acquire(false).unwrap();
    let (waiter, events) = watched(&controller, Duration::ZERO);

    let refused = waiter.acquire(false).unwrap_err();
    assert_eq!(refused.code, "busy");
    assert_eq!(refused.holder, Some(Holder::Agent));
    assert_eq!(
        refused.error,
        "Another Backstage controller is active: wait for it to finish, or release it in the viewer."
    );
    assert!(
        refused.details.is_empty(),
        "the reply says nothing of a wait"
    );
    assert!(events.try_recv().is_err(), "nothing waited for");
}

#[test]
fn the_person_in_control_is_never_waited_for() {
    if !backstage_core::test_support::isolated("tests::the_person_in_control_is_never_waited_for") {
        return;
    }
    let directory = tempfile::tempdir().unwrap();
    let controller = Controller::at(505, directory.path());
    let _person = controller.acquire_for_person(Beside::Commands).unwrap();
    let (waiter, events) = watched(&controller, Duration::from_secs(5));

    let refused = waiter.acquire(false).unwrap_err();
    assert_eq!(refused.code, "busy");
    assert_eq!(refused.error, backstage_core::error::PERSON_HAS_CONTROL);
    assert_eq!(refused.holder, Some(Holder::Person));
    assert_eq!(refused.details["waited"], 0);
    assert!(events.try_recv().is_err(), "nothing waited for");
}

#[test]
fn the_person_taking_control_during_a_wait_ends_it_at_once() {
    if !backstage_core::test_support::isolated(
        "tests::the_person_taking_control_during_a_wait_ends_it_at_once",
    ) {
        return;
    }
    let directory = tempfile::tempdir().unwrap();
    let controller = Controller::at(505, directory.path());
    let _held = controller.acquire(false).unwrap();
    let (waiter, events) = watched(&controller, Duration::from_secs(60));
    let waiting = acquiring(waiter.clone(), false);
    assert_eq!(told(&events), WaitEvent::Began);
    assert!(!waiting.is_finished());
    fs::write(&controller.person, b"").unwrap();
    assert_eq!(told(&events), WaitEvent::Ended);
    let refused = waiting.join().unwrap().unwrap_err();
    assert_eq!(refused.code, "busy");
    assert_eq!(refused.holder, Some(Holder::Person));

    let started = waiter.until.unwrap() - waiter.wait;
    let lock = backstage_core::files::open_lock(&controller.lock).unwrap();
    let refused = waiter
        .try_take(&lock, started, true, || {
            started + Duration::from_millis(1100)
        })
        .unwrap_err();
    assert_eq!(refused.details["waited"], 1, "seen partway through");
}

#[test]
fn a_stop_noted_before_or_during_a_wait_ends_it_at_once() {
    if !backstage_core::test_support::isolated(
        "tests::a_stop_noted_before_or_during_a_wait_ends_it_at_once",
    ) {
        return;
    }
    let directory = tempfile::tempdir().unwrap();
    let controller = Controller::at(505, directory.path());
    let held = controller.acquire(false).unwrap();
    let (waiter, events) = watched(&controller, Duration::from_secs(60));
    let waiter = waiter.heeding_stop();

    controller.note_stop(true).unwrap();
    assert_eq!(waiter.acquire(false).unwrap_err().code, "stopped");
    assert!(events.try_recv().is_err(), "nothing waited for");
    let refused = controller
        .clone()
        .heeding_stop()
        .acquire(false)
        .unwrap_err();
    assert_eq!(refused.code, "busy", "no wait, today's answer");
    controller.note_stop(false).unwrap();

    let waiting = acquiring(waiter, false);
    assert_eq!(told(&events), WaitEvent::Began);
    controller.note_stop(true).unwrap();
    assert_eq!(told(&events), WaitEvent::Ended);
    let refused = waiting.join().unwrap().unwrap_err();
    assert_eq!(refused.code, "stopped");
    assert_eq!(refused.error, Error::stopped().error);

    // What a Stop does not refuse, such as recovery, keeps waiting for the lock.
    let (recovery, events) = watched(&controller, Duration::from_secs(60));
    let waiting = acquiring(recovery, true);
    assert_eq!(told(&events), WaitEvent::Began);
    drop(held);
    assert_eq!(told(&events), WaitEvent::Ended);
    waiting.join().unwrap().unwrap();
}

#[test]
fn a_stop_noted_as_the_holder_lets_go_refuses_the_control_a_wait_takes() {
    if !backstage_core::test_support::isolated(
        "tests::a_stop_noted_as_the_holder_lets_go_refuses_the_control_a_wait_takes",
    ) {
        return;
    }
    let directory = tempfile::tempdir().unwrap();
    let controller = Controller::at(505, directory.path());
    let held = controller.acquire(false).unwrap();
    let (began, waits) = std::sync::mpsc::channel();
    let (go, gone) = std::sync::mpsc::channel::<()>();
    let gone = std::sync::Mutex::new(gone);
    // The waiter's next try comes only once the Stop is noted and the
    // lock let go, so that try takes it.
    let waiter = controller
        .clone()
        .waiting(Duration::from_secs(5))
        .heeding_stop()
        .on_wait(move |event| {
            if event == WaitEvent::Began {
                began.send(()).unwrap();
                gone.lock().unwrap().recv().unwrap();
            }
        });
    let waiting = acquiring(waiter, false);

    waits.recv_timeout(Duration::from_secs(5)).unwrap();
    controller.note_stop(true).unwrap();
    drop(held);
    go.send(()).unwrap();
    assert_eq!(waiting.join().unwrap().unwrap_err().code, "stopped");

    controller.note_stop(false).unwrap();
    assert!(
        controller.acquire(false).is_ok(),
        "the refused lock was let go"
    );
}

#[test]
fn a_holder_killed_while_others_wait_hands_control_on_at_once() {
    const TEST: &str = "tests::a_holder_killed_while_others_wait_hands_control_on_at_once";
    hold_if_holder();
    if !backstage_core::test_support::isolated(TEST) {
        return;
    }
    let directory = tempfile::tempdir().unwrap();
    let controller = Controller::at(505, &directory.path().join("state"));
    let mut child = holder(TEST, directory.path());
    child.expect("ready");
    let pending = controller.pending().unwrap();
    assert_eq!(pending.len(), 1);

    let (waiter, events) = watched(&controller, Duration::from_secs(10));
    let waiting = acquiring(waiter, false);
    assert_eq!(told(&events), WaitEvent::Began);
    assert!(!waiting.is_finished(), "the successor is excluded");
    assert_eq!(controller.acquire(false).unwrap_err().code, "busy");
    child.process.kill().unwrap();
    assert!(!child.wait().success());
    assert_eq!(told(&events), WaitEvent::Ended);
    let outcome = waiting.join().unwrap();
    assert_eq!(controller.pending().unwrap(), pending);
    assert_eq!(controller.unresolved().unwrap(), pending);
    assert_eq!(
        outcome.unwrap_err().code,
        "uncertain",
        "the killed command's change is unknown"
    );

    let ownership = controller.acquire(true).unwrap();
    controller.clear().unwrap();
    assert!(controller.pending().unwrap().is_empty());
    drop(ownership);
    assert!(controller.acquire(false).is_ok());
}

#[test]
fn recovery_waits_for_the_lock_but_never_for_an_executor_still_running() {
    if !backstage_core::test_support::isolated(
        "tests::recovery_waits_for_the_lock_but_never_for_an_executor_still_running",
    ) {
        return;
    }
    let directory = tempfile::tempdir().unwrap();
    let controller = Controller::at(505, directory.path());
    let held = controller.acquire(false).unwrap();
    let running = controller.quarantine().unwrap();
    let (recovery, events) = watched(&controller, Duration::from_secs(60));
    let waiting = acquiring(recovery, true);

    assert_eq!(told(&events), WaitEvent::Began);
    assert!(!waiting.is_finished(), "recovery still needs the lock");
    drop(held);
    assert_eq!(told(&events), WaitEvent::Ended);
    let refused = waiting.join().unwrap().unwrap_err();
    assert_eq!(
        controller.pending().unwrap(),
        [running.generation().to_owned()]
    );
    assert_eq!(refused.code, "busy");
    assert!(
        refused.error.contains("executor is still carrying out"),
        "{}",
        refused.error
    );

    controller.clear_if(&running).unwrap();
    drop(running);
    let (recovery, events) = watched(&controller, Duration::from_secs(60));
    drop(recovery.acquire(true).unwrap());
    assert!(events.try_recv().is_err(), "nothing left to wait for");
}

#[test]
fn a_wait_tells_its_hook_when_it_begins_and_when_it_ends() {
    if !backstage_core::test_support::isolated(
        "tests::a_wait_tells_its_hook_when_it_begins_and_when_it_ends",
    ) {
        return;
    }
    let directory = tempfile::tempdir().unwrap();
    let controller = Controller::at(505, directory.path());
    let (waiter, events) = watched(&controller, Duration::from_secs(5));
    drop(waiter.acquire(false).unwrap());
    assert!(
        events.try_recv().is_err(),
        "taken at once, nothing waited for"
    );

    // Taken after a wait.
    let held = controller.acquire(false).unwrap();
    let waiting = acquiring(waiter, false);
    assert_eq!(told(&events), WaitEvent::Began);
    assert!(events.try_recv().is_err(), "still waiting");
    drop(held);
    waiting.join().unwrap().unwrap();
    assert_eq!(told(&events), WaitEvent::Ended);

    // Refused once the wait ran out.
    let _held = controller.acquire(false).unwrap();
    let (waiter, events) = watched(&controller, Duration::from_millis(300));
    assert_eq!(waiter.acquire(false).unwrap_err().code, "busy");
    assert_eq!(told(&events), WaitEvent::Began);
    assert_eq!(told(&events), WaitEvent::Ended);
    assert!(events.try_recv().is_err(), "told once each");
}

#[test]
fn a_poll_is_about_a_tenth_of_a_second_and_never_past_the_wait() {
    for jitter in 75..=125 {
        assert_eq!(
            poll_with(Duration::from_secs(1), jitter),
            Duration::from_millis(jitter)
        );
    }
    assert_eq!(
        poll_with(Duration::from_millis(30), 100),
        Duration::from_millis(30)
    );
    for _ in 0..100 {
        let slept = poll(Duration::from_secs(1));
        assert!(
            (Duration::from_millis(75)..=Duration::from_millis(125)).contains(&slept),
            "{slept:?}"
        );
    }
}

#[test]
fn a_person_asking_for_control_goes_before_agents_already_in_line() {
    if !backstage_core::test_support::isolated(
        "tests::a_person_asking_for_control_goes_before_agents_already_in_line",
    ) {
        return;
    }
    let directory = tempfile::tempdir().unwrap();
    let controller = Controller::at(505, directory.path());
    let held = controller.acquire(false).unwrap();
    let (agent, events) = watched(&controller, Duration::from_secs(5));
    let (took, taken) = std::sync::mpsc::channel();
    let (go, gone) = std::sync::mpsc::channel::<()>();
    let waiting = std::thread::spawn(move || {
        let ownership = agent.acquire(false)?;
        took.send(()).unwrap();
        let _ = gone.recv_timeout(Duration::from_secs(5));
        drop(ownership);
        Ok::<_, Error>(())
    });
    assert_eq!(told(&events), WaitEvent::Began);

    // Take Control, pressed while an agent holds and another waits: the app
    // asks again a moment later, as the viewer's service answered busy.
    let mut lease = Lease::new(Duration::from_secs(10));
    assert_eq!(lease.acquire(&controller).unwrap_err().code, "busy");
    drop(held);
    let overtaken = taken.recv_timeout(Duration::from_millis(500)).is_ok();
    let person = lease.acquire(&controller);
    let _ = go.send(());
    let _ = waiting.join().unwrap();
    assert!(
        person.is_ok(),
        "an agent that waited took control first ({overtaken}): {person:?}"
    );
}

/// How often the app's five tries, a second apart, all miss while `agents`
/// each repeat a `hold` with a `gap` between their commands. A measurement,
/// run by hand: cargo test -p backstage-control -- --ignored --nocapture.
#[test]
#[ignore = "a measurement that takes about a minute"]
fn how_often_take_control_misses_behind_busy_agents() {
    const TRIALS: usize = 60;
    for (agents, hold, gap) in [
        (1, 1500, 100),
        (2, 1500, 100),
        (3, 1500, 100),
        (3, 300, 100),
    ] {
        let missed: usize = std::thread::scope(|scope| {
            let trials: Vec<_> = (0..TRIALS)
                .map(|trial| {
                    scope.spawn(move || {
                        let directory = tempfile::tempdir().unwrap();
                        let controller = Controller::at(505, directory.path());
                        let done = std::sync::atomic::AtomicBool::new(false);
                        std::thread::scope(|scope| {
                            for agent in 0..agents {
                                let (controller, done) = (&controller, &done);
                                scope.spawn(move || {
                                    std::thread::sleep(Duration::from_millis(agent * 40));
                                    while !done.load(std::sync::atomic::Ordering::Relaxed) {
                                        let one =
                                            controller.clone().waiting(Duration::from_secs(30));
                                        if let Ok(held) = one.acquire(false) {
                                            std::thread::sleep(Duration::from_millis(hold));
                                            drop(held);
                                        }
                                        std::thread::sleep(Duration::from_millis(gap));
                                    }
                                });
                            }
                            std::thread::sleep(Duration::from_millis(
                                2000 + (trial as u64 * 37) % 1600,
                            ));
                            let mut lease = Lease::new(Duration::from_secs(10));
                            let got = (0..5).any(|attempt| {
                                if attempt > 0 {
                                    std::thread::sleep(Duration::from_secs(1));
                                }
                                lease.acquire(&controller).is_ok()
                            });
                            done.store(true, std::sync::atomic::Ordering::Relaxed);
                            drop(lease);
                            usize::from(!got)
                        })
                    })
                })
                .collect();
            trials.into_iter().map(|trial| trial.join().unwrap()).sum()
        });
        println!(
            "{agents} agents, {hold} ms held, {gap} ms between: Take Control gave up {missed} of {TRIALS} times"
        );
    }
}

#[test]
fn agents_give_way_only_while_the_person_still_asks() {
    let directory = tempfile::tempdir().unwrap();
    let controller = Controller::at(505, directory.path());
    let held = controller.acquire(false).unwrap();
    let mut lease = Lease::default();
    assert_eq!(lease.acquire(&controller).unwrap_err().code, "busy");
    drop(held);
    let refused = controller.acquire(false).unwrap_err();
    assert_eq!(refused.code, "busy");

    let mut asked = Note::read(&controller.wanted).unwrap();
    asked.since -= ms(WANTED_FOR);
    asked.write(&controller.wanted).unwrap();
    drop(controller.acquire(false).unwrap());

    asked.since = now_ms() + 60_000;
    asked.write(&controller.wanted).unwrap();
    drop(controller.acquire(false).unwrap());

    asked.since = now_ms();
    asked.process.pid = i32::MAX;
    asked.write(&controller.wanted).unwrap();
    drop(controller.acquire(false).unwrap());
}

#[test]
fn control_the_person_got_or_was_refused_for_good_leaves_no_wish_behind() {
    let directory = tempfile::tempdir().unwrap();
    let controller = Controller::at(505, directory.path());
    let mut lease = Lease::default();
    lease.acquire(&controller).unwrap();
    assert!(!controller.wanted.exists());
    lease.release();

    let _ = controller.quarantine().unwrap();
    assert_eq!(lease.acquire(&controller).unwrap_err().code, "uncertain");
    assert!(!controller.wanted.exists());
}

#[test]
fn a_paused_command_that_holds_control_is_named() {
    let directory = tempfile::tempdir().unwrap();
    let controller = Controller::at(505, directory.path());
    let _held = controller.acquire(false).unwrap();
    let mut child =
        backstage_core::spawn::spawn(std::process::Command::new("/bin/sleep").arg("30")).unwrap();
    let pid = i32::try_from(child.id()).unwrap();
    let mut note = Note::now(None).unwrap();
    note.process = backstage_core::process::info(pid)
        .unwrap()
        .unwrap()
        .instance;
    note.write(&controller.holder).unwrap();
    assert!(
        controller
            .acquire(false)
            .unwrap_err()
            .details
            .get("pausedProcess")
            .is_none()
    );

    nix::sys::signal::kill(nix::unistd::Pid::from_raw(pid), nix::sys::signal::SIGSTOP).unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    while note.process.state() != State::Stopped && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(5));
    }
    let refused = controller.acquire(false).unwrap_err();
    child.kill().unwrap();
    child.wait().unwrap();
    assert_eq!(refused.details["pausedProcess"], pid);
    assert!(refused.error.contains("is paused"), "{refused:?}");
}

#[test]
fn a_marker_that_is_not_text_is_one_unknown_change_recovery_settles() {
    for bytes in [&b"not json"[..], &[0xff, 0xfe][..]] {
        let directory = tempfile::tempdir().unwrap();
        let controller = Controller::at(505, directory.path());
        fs::write(&controller.marker, bytes).unwrap();
        assert_eq!(controller.acquire(false).unwrap_err().code, "uncertain");
        let pending = controller.pending().map(|pending| pending.len());
        let recovered = controller
            .acquire(true)
            .and_then(|_ownership| controller.clear());
        assert!(
            matches!(pending, Ok(1)) && recovered.is_ok(),
            "{bytes:?}: pending {pending:?}, recovery {recovered:?}"
        );
        assert!(controller.acquire(false).is_ok());
    }
}

#[test]
fn a_lock_file_replaced_while_waited_for_is_taken_again_at_its_path() {
    if !backstage_core::test_support::isolated(
        "tests::a_lock_file_replaced_while_waited_for_is_taken_again_at_its_path",
    ) {
        return;
    }
    let directory = tempfile::tempdir().unwrap();
    let controller = Controller::at(505, directory.path());
    let held = controller.acquire(false).unwrap();
    let (waiter, events) = watched(&controller, Duration::from_secs(5));
    let waiting = std::thread::spawn(move || waiter.acquire(false));
    assert_eq!(told(&events), WaitEvent::Began);

    // A cleaning tool removes the lock file the waiter already opened.
    fs::remove_file(&controller.lock).unwrap();
    drop(held);
    let second = waiting.join().unwrap().unwrap();
    let third = controller.acquire(false);
    assert!(
        third.is_err(),
        "two controllers hold the helper at once: {second:?} and {third:?}"
    );
}

/// Where the controller keeps its state for real, under a home that a
/// cleaning tool empties the caches of.
#[test]
fn clearing_the_accounts_caches_loses_no_control_state() {
    let desktop = Desktop::from(backstage_core::user::User { uid: 505 });
    // Only the path is read: nothing is made or opened there.
    let real = Controller::new(&desktop).unwrap().directory;
    let home = tempfile::tempdir().unwrap();
    let kept = real.strip_prefix(super::home().unwrap()).unwrap();
    let controller = Controller::in_directory(&desktop, &home.path().join(kept));
    let person = controller.acquire_for_person(Beside::Commands).unwrap();
    let hold = PrivateHold {
        site: "example.com".into(),
        kind: HoldKind::SignIn,
    };
    controller
        .begin_private(person.generation.as_deref().unwrap(), &hold)
        .unwrap();
    drop(controller.quarantine().unwrap());
    controller.note_stop(true).unwrap();
    assert!(controller.screen_visible().is_err());

    let caches = home.path().join("Library/Caches");
    if caches.exists() {
        fs::remove_dir_all(&caches).unwrap();
    }

    let next = controller.take_lock();
    assert_eq!(
        (
            next.is_err(),
            controller.pending().unwrap().len(),
            controller.stop_noted(),
            controller.screen_visible().is_err(),
        ),
        (true, 1, true, true),
        "(a second controller is refused, unknown changes kept, Stop kept, sign-in hidden)"
    );
}
