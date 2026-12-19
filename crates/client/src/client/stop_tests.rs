use super::*;
use crate::{
    client::tests::{answer, answering, dispatched, native_client, received},
    test_support::client_in,
};
use std::fs;

const NO_HELPER: &str =
    "The helper isn't running. A background job left there ends as soon as it runs again";

#[tokio::test]
async fn a_successful_but_uncertain_resume_keeps_the_local_stop() {
    let (_dir, mut client, listener, _session) = native_client();
    client.actor = Actor::Viewer;
    client.controller.note_stop(true).unwrap();
    let mut caller = Box::pin(client.hold(false));
    let mut hello = dispatched(&mut caller, &listener, "hello").await;
    answer(&mut hello, json!({"ok": true, "capabilities": ["hold"]})).await;
    let mut hold = dispatched(&mut caller, &listener, "hold").await;
    answer(
        &mut hold,
        json!({"ok": true, "held": false, "kept": true, "uncertain": true}),
    )
    .await;
    let result = caller.await;
    assert!(client.controller.stop_noted());
    let error = result.unwrap_err();
    assert_eq!(error.code, Code::Uncertain);
    assert!(error.uncertain);
}

#[tokio::test]
async fn only_the_person_resumes_agents() {
    let dir = tempfile::tempdir().unwrap();
    let client = client_in(dir.path());
    assert_eq!(client.hold(false).await.unwrap_err().code, "stopped");
}

#[tokio::test]
async fn a_running_command_hears_of_a_stop_from_its_saved_marker() {
    let dir = tempfile::tempdir().unwrap();
    let client = client_in(dir.path());
    let marker = client.config.input_socket.with_extension("stopped");

    let waiting = tokio::time::timeout(Duration::from_millis(500), client.stopped_while_running());
    assert!(waiting.await.is_err(), "no stop, no end");

    std::fs::write(&marker, b"").unwrap();
    let heard = tokio::time::timeout(Duration::from_secs(2), client.stopped_while_running());
    assert!(heard.await.is_ok(), "the stop is heard within a moment");
}

#[tokio::test]
async fn a_stop_returns_ok_with_the_native_problem_when_native_hold_fails() {
    let (_dir, mut person, input, _session) = native_client();
    person.actor = Actor::Viewer;
    // No daemon runs, so it hears of the Stop once it does.
    person.transport.path = person.config.socket_path.clone();
    let mut stopping = Box::pin(person.hold(true));
    let mut hello = dispatched(&mut stopping, &input, "hello").await;
    answer(&mut hello, json!({"ok": true, "capabilities": ["hold"]})).await;
    let mut hold = dispatched(&mut stopping, &input, "hold").await;
    answer(
        &mut hold,
        json!({"ok": false, "error": "Cleanup failed", "uncertain": false}),
    )
    .await;

    assert_eq!(
        stopping.await.unwrap(),
        json!({
            "ok": true,
            "held": true,
            "kept": true,
            "warnings": ["The helper's input service reported a problem while stopping: Cleanup failed. Agents are stopped here all the same.", NO_HELPER],
        })
    );
    assert!(person.controller.stop_noted());
}

#[tokio::test]
async fn a_stop_returns_ok_with_uncertainty_and_a_warning_when_native_hold_is_uncertain() {
    let (_dir, mut person, input, _session) = native_client();
    person.actor = Actor::Viewer;
    // No daemon runs, so it hears of the Stop once it does.
    person.transport.path = person.config.socket_path.clone();
    let mut stopping = Box::pin(person.hold(true));
    let mut hello = dispatched(&mut stopping, &input, "hello").await;
    answer(&mut hello, json!({"ok": true, "capabilities": ["hold"]})).await;
    let mut hold = dispatched(&mut stopping, &input, "hold").await;
    answer(
        &mut hold,
        json!({"ok": false, "error": "Cleanup failed", "uncertain": true}),
    )
    .await;

    assert_eq!(
        stopping.await.unwrap(),
        json!({
            "ok": true,
            "held": true,
            "kept": true,
            "uncertain": true,
            "warnings": ["The helper's input service may or may not have been told. Agents are stopped here all the same.", NO_HELPER],
        })
    );
    assert!(person.controller.stop_noted());
}

#[tokio::test]
async fn resume_keeps_the_local_stop_until_the_helpers_stop_can_be_cleared() {
    let (_dir, client, listener, _session) = native_client();
    let mut person = client;
    person.actor = Actor::Viewer;
    person.transport.path = person.config.socket_path.clone();
    let marker = person.config.input_socket.with_extension("stopped");
    let mut stopping = Box::pin(person.hold(true));
    let mut hello = dispatched(&mut stopping, &listener, "hello").await;
    answer(&mut hello, json!({"ok": true, "capabilities": ["hold"]})).await;
    let mut hold = dispatched(&mut stopping, &listener, "hold").await;
    fs::write(&marker, b"").unwrap();
    answer(&mut hold, json!({"ok": true, "held": true, "kept": true})).await;
    assert_eq!(stopping.await.unwrap()["held"], true);
    drop(listener);

    let error = person.hold(false).await.unwrap_err();
    assert_eq!(error.code, "stopped");
    assert!(
        error
            .error
            .contains("Recover input before agents can resume")
    );
    assert!(person.controller.stop_noted());
    assert!(marker.exists());
    let mut agent = person.clone();
    agent.actor = Actor::Agent;
    assert_eq!(agent.require_going().await.unwrap_err().code, "stopped");

    fs::remove_file(marker).unwrap();
    assert_eq!(person.hold(false).await.unwrap()["held"], false);
    assert!(!person.controller.stop_noted());
}

#[tokio::test]
async fn resume_clears_the_local_stop_only_after_both_services_acknowledge() {
    let refused = json!({"ok": false, "code": "native", "error": "refused", "held": false});
    let held = json!({"ok": true, "held": false});
    let still_stopped = json!({"ok": false, "code": "stopped", "error": "refused"});
    let uncertain = json!({"ok": true, "action": "resume", "uncertain": true});
    let resumed = json!({"ok": true, "op": "job", "action": "resume"});
    for (native, daemon, goes_on) in [
        (refused, None, false),
        (held.clone(), Some(still_stopped), false),
        (held.clone(), Some(uncertain), false),
        (held, Some(resumed), true),
    ] {
        let (_dir, client, listener, _session) = native_client();
        let mut person = client;
        person.actor = Actor::Viewer;
        person.controller.note_stop(true).unwrap();
        let mut resuming = Box::pin(person.hold(false));
        let mut hello = dispatched(&mut resuming, &listener, "hello").await;
        assert!(person.controller.stop_noted());
        answer(&mut hello, json!({"ok": true, "capabilities": ["hold"]})).await;
        let mut hold = dispatched(&mut resuming, &listener, "hold").await;
        assert!(person.controller.stop_noted());
        answer(&mut hold, native).await;
        if let Some(reply) = daemon {
            let (mut jobs, request) = received(&mut resuming, &listener, "job").await;
            assert_eq!(request, json!({"op": "job", "action": "resume"}));
            assert!(person.controller.stop_noted());
            answer(&mut jobs, reply).await;
        }
        assert_eq!(resuming.await.is_ok(), goes_on);
        assert_eq!(person.controller.stop_noted(), !goes_on);
    }
}

#[tokio::test]
async fn a_stop_that_cannot_be_noted_still_reaches_the_input_service_and_jobs() {
    use std::os::unix::fs::PermissionsExt;
    let (dir, mut person, input, _session) = native_client();
    person.actor = Actor::Viewer;
    person.transport.path = dir.path().join("daemon.sock");
    let daemon = tokio::net::UnixListener::bind(&person.transport.path).unwrap();
    let native = answering(input, |request| match request["op"].as_str() {
        Some("hello") => json!({"ok": true, "capabilities": ["hold"]}),
        _ => json!({"ok": true, "held": true, "kept": true}),
    });
    let jobs = answering(
        daemon,
        |_| json!({"ok": true, "op": "job", "action": "stop-all", "stopping": 1}),
    );

    let state = dir.path().join("state");
    fs::create_dir(&state).unwrap();
    fs::set_permissions(&state, fs::Permissions::from_mode(0o500)).unwrap();
    let outcome = person.hold(true).await;
    fs::set_permissions(&state, fs::Permissions::from_mode(0o700)).unwrap();
    assert!(!person.controller.stop_noted(), "the note really failed");

    let holds = native
        .lock()
        .unwrap()
        .iter()
        .filter(|request| request["op"] == "hold" && request["on"] == true)
        .count();
    let stops = jobs
        .lock()
        .unwrap()
        .iter()
        .filter(|request| request["action"] == "stop-all")
        .count();
    assert_eq!(
        (holds, stops),
        (1, 1),
        "(input service holds, job stops); the person heard {outcome:?}"
    );
}

fn stop_state(person: &Client) -> Stop {
    person.controller.stop_state()
}

#[tokio::test]
async fn a_stop_is_told_again_until_both_helper_services_confirm_it() {
    let (dir, mut person, input, _session) = native_client();
    person.actor = Actor::Viewer;
    person.transport.path = dir.path().join("daemon.sock");
    let native = answering(input, |request| match request["op"].as_str() {
        Some("hello") => json!({"ok": true, "capabilities": ["hold"]}),
        _ => json!({"ok": true, "held": true, "kept": true}),
    });
    assert_eq!(
        person.hold(true).await.unwrap()["warnings"],
        json!([NO_HELPER])
    );
    assert_eq!(stop_state(&person), Stop::Stopping);
    assert!(person.settle_stop().await);
    assert_eq!(stop_state(&person), Stop::Stopping);

    let daemon = tokio::net::UnixListener::bind(&person.transport.path).unwrap();
    let jobs = answering(
        daemon,
        |_| json!({"ok": true, "op": "job", "action": "stop-all", "stopping": 1}),
    );
    assert!(person.settle_stop().await);
    assert_eq!(stop_state(&person), Stop::Stopped);
    assert!(!person.settle_stop().await, "nothing left to tell");
    assert_eq!(jobs.lock().unwrap().len(), 1);
    assert_eq!(native.lock().unwrap().len(), 6);
}

#[tokio::test]
async fn a_stop_the_input_service_could_not_save_is_told_again() {
    let (dir, mut person, input, _session) = native_client();
    person.actor = Actor::Viewer;
    person.transport.path = dir.path().join("daemon.sock");
    let daemon = tokio::net::UnixListener::bind(&person.transport.path).unwrap();
    answering(
        daemon,
        |_| json!({"ok": true, "op": "job", "action": "stop-all"}),
    );
    answering(input, |request| match request["op"].as_str() {
        Some("hello") => json!({"ok": true, "capabilities": ["hold"]}),
        _ => json!({"ok": true, "held": true, "kept": false}),
    });
    assert!(person.hold(true).await.unwrap()["warnings"][0].is_string());
    assert_eq!(stop_state(&person), Stop::Stopping);
}

#[tokio::test]
async fn a_stop_the_helper_could_not_save_for_its_jobs_is_told_again() {
    let (dir, mut person, input, _session) = native_client();
    person.actor = Actor::Viewer;
    person.transport.path = dir.path().join("daemon.sock");
    let daemon = tokio::net::UnixListener::bind(&person.transport.path).unwrap();
    answering(
        daemon,
        |_| json!({"ok": true, "op": "job", "action": "stop-all", "unsaved": true}),
    );
    answering(input, |request| match request["op"].as_str() {
        Some("hello") => json!({"ok": true, "capabilities": ["hold"]}),
        _ => json!({"ok": true, "held": true, "kept": true}),
    });
    let reply = person.hold(true).await.unwrap();
    assert!(
        reply["warnings"][0]
            .as_str()
            .unwrap()
            .contains("could not save")
    );
    assert_eq!(stop_state(&person), Stop::Stopping);
}

#[tokio::test]
async fn a_stop_nobody_could_keep_or_hear_is_an_error() {
    use std::os::unix::fs::PermissionsExt;
    let (dir, mut person, input, _session) = native_client();
    person.actor = Actor::Viewer;
    drop(input);
    person.transport.path = person.config.socket_path.clone();
    let state = dir.path().join("state");
    fs::create_dir(&state).unwrap();
    fs::set_permissions(&state, fs::Permissions::from_mode(0o500)).unwrap();
    let error = person.hold(true).await.unwrap_err();
    fs::set_permissions(&state, fs::Permissions::from_mode(0o700)).unwrap();
    assert!(
        error.error.starts_with("Agents may still be running"),
        "{error:?}"
    );
}

#[tokio::test]
async fn a_stop_pressed_while_a_resume_is_under_way_holds() {
    let (dir, mut person, input, _session) = native_client();
    person.actor = Actor::Viewer;
    person.transport.path = dir.path().join("no-daemon.sock");
    person.controller.note_stop(true).unwrap();
    let controller = person.controller.clone();
    let heard = answering(input, move |request| {
        if request["on"] == false {
            controller.advance_stop(StopEvent::Stop).unwrap();
        }
        match request["op"].as_str() {
            Some("hello") => json!({"ok": true, "capabilities": ["hold"]}),
            _ => json!({"ok": true, "held": request["on"], "kept": true}),
        }
    });
    assert_eq!(person.hold(false).await.unwrap_err().code, Code::Stopped);
    assert_eq!(stop_state(&person), Stop::Stopping);
    let last = heard.lock().unwrap().last().cloned().unwrap();
    assert_eq!((&last["op"], &last["on"]), (&json!("hold"), &json!(true)));
}

#[tokio::test]
async fn a_failed_resume_leaves_agents_stopped_and_the_helper_told_again() {
    let (_dir, mut person, input, _session) = native_client();
    person.actor = Actor::Viewer;
    person.controller.note_stop(true).unwrap();
    answering(input, |request| match request["op"].as_str() {
        Some("hello") => json!({"ok": true, "capabilities": ["hold"]}),
        _ => json!({"ok": false, "code": "io", "error": "No"}),
    });
    assert!(person.hold(false).await.is_err());
    assert_eq!(stop_state(&person), Stop::Stopping);
}

#[tokio::test]
async fn resume_waits_for_a_stop_the_absent_daemon_still_keeps() {
    let dir = tempfile::tempdir().unwrap();
    let mut person = client_in(dir.path());
    person.actor = Actor::Viewer;
    person.transport.path = dir.path().join("daemon.sock");
    person.controller.note_stop(true).unwrap();
    let marker = dir.path().join(JOBS_STOPPED);
    fs::write(&marker, b"").unwrap();
    assert_eq!(person.hold(false).await.unwrap_err().code, Code::Stopped);
    assert!(person.controller.stop_noted());

    fs::remove_file(&marker).unwrap();
    assert_eq!(person.hold(false).await.unwrap()["held"], false);
    assert!(!person.controller.stop_noted());
}

#[tokio::test]
async fn a_resume_that_cannot_lock_the_stop_changes_nothing() {
    let (dir, mut person, input, _session) = native_client();
    person.actor = Actor::Viewer;
    person.transport.path = dir.path().join("no-daemon.sock");
    person.controller.note_stop(true).unwrap();
    let lock = person.controller.stop_path().with_extension("stop.lock");
    let held = backstage_core::files::open_lock(&lock).unwrap();
    backstage_core::files::lock_within(
        &held,
        backstage_core::files::Lock::Exclusive,
        Duration::ZERO,
    )
    .unwrap();
    let heard = answering(input, |_| json!({"ok": true}));
    assert_eq!(person.hold(false).await.unwrap_err().code, Code::Busy);
    assert!(person.controller.stop_noted());
    assert!(heard.lock().unwrap().is_empty());
}

#[tokio::test]
async fn a_resume_that_cannot_be_noted_still_lets_agents_go_on() {
    use std::os::unix::fs::PermissionsExt;
    let (dir, mut person, input, _session) = native_client();
    person.actor = Actor::Viewer;
    person.transport.path = dir.path().join("no-daemon.sock");
    person.controller.note_stop(true).unwrap();
    fs::set_permissions(
        person.controller.stop_path(),
        fs::Permissions::from_mode(0o400),
    )
    .unwrap();
    answering(input, |request| match request["op"].as_str() {
        Some("hello") => json!({"ok": true, "capabilities": ["hold"]}),
        _ => json!({"ok": true, "held": request["on"], "kept": true}),
    });
    assert_eq!(person.hold(false).await.unwrap()["held"], false);
    assert_eq!(stop_state(&person), Stop::Running);
}

#[tokio::test]
async fn telling_a_stop_again_never_outlasts_a_resume() {
    let (dir, mut person, input, _session) = native_client();
    person.actor = Actor::Viewer;
    person.transport.path = dir.path().join("no-daemon.sock");
    person.controller.advance_stop(StopEvent::Stop).unwrap();
    let again = person.clone();
    let mut again = Box::pin(async { Ok::<_, Error>(again.settle_stop().await) });
    let mut hello = dispatched(&mut again, &input, "hello").await;

    let heard = answering(input, |request| match request["op"].as_str() {
        Some("hello") => json!({"ok": true, "capabilities": ["hold"]}),
        _ => json!({"ok": true, "held": request["on"], "kept": true}),
    });
    let mut resuming = tokio::spawn(async move { person.hold(false).await });
    let early = tokio::time::timeout(Duration::from_millis(500), &mut resuming).await;
    assert!(early.is_err(), "the Stop was still being told: {early:?}");
    answer(&mut hello, json!({"ok": true, "capabilities": ["hold"]})).await;
    assert!(again.await.unwrap());
    assert_eq!(resuming.await.unwrap().unwrap()["held"], false);
    let last = heard.lock().unwrap().last().cloned().unwrap();
    assert_eq!((&last["op"], &last["on"]), (&json!("hold"), &json!(false)));
}

#[tokio::test]
async fn a_stop_pressed_during_a_resume_on_a_full_disk_holds() {
    use std::os::unix::fs::PermissionsExt;
    let (dir, mut person, input, _session) = native_client();
    person.actor = Actor::Viewer;
    person.transport.path = dir.path().join("no-daemon.sock");
    person.controller.note_stop(true).unwrap();
    fs::set_permissions(
        person.controller.stop_path(),
        fs::Permissions::from_mode(0o400),
    )
    .unwrap();
    let controller = person.controller.clone();
    let heard = answering(input, move |request| {
        if request["on"] == false {
            controller.advance_stop(StopEvent::Stop).unwrap();
        }
        match request["op"].as_str() {
            Some("hello") => json!({"ok": true, "capabilities": ["hold"]}),
            _ => json!({"ok": true, "held": request["on"], "kept": true}),
        }
    });
    assert_eq!(person.hold(false).await.unwrap_err().code, Code::Stopped);
    assert!(person.controller.stop_noted());
    assert_eq!(heard.lock().unwrap().last().unwrap()["on"], true);
}
