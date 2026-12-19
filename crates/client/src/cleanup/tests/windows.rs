use super::{super::live::Live, *};
use crate::{
    activity_log,
    task::BrowserWindow,
    test_support::{Helper, completed},
};
use backstage_core::{
    session::{ELEMENT_ACTIONS, FOCUS_APP, FOCUS_DOCK, FOCUS_WINDOW, LOOKS},
    test_support::UID,
};
use receipt::Reason;

fn window(number: i64) -> BrowserWindow {
    BrowserWindow {
        app: "Google Chrome".into(),
        bundle_id: "com.google.Chrome".into(),
        pid: 812,
        start: [5, 6],
        security_session_id: 42,
        number,
    }
}

#[tokio::test]
async fn a_window_the_task_opened_is_closed_after_everything_else_and_settled() {
    let place = Place::new();
    let key = session("browsing");
    let task = default_task(&key);
    place.claim(&task, Owned::Window(window(3)));
    let copy = place.copy(Some(&key));
    place.claim(&task, Owned::Copy { id: copy.clone() });
    let fake = Fake::at(&place.root);
    let scope = own(&key);

    let seen = preview(&fake, &place.output, &scope, &place.loaded(&scope))
        .await
        .unwrap();
    assert_eq!(kinds(&seen), ["quit", "remove-copy", "close-window"]);
    assert_eq!(seen["steps"][2]["app"], "Google Chrome");
    assert_eq!(seen["steps"][2]["window"], 3);
    assert_eq!(fake.logged(), ["plan-states"], "a preview closes nothing");
    fake.log.borrow_mut().clear();

    let reply = place.apply(&fake, &scope).await;
    assert_eq!(reply["ok"], true);
    assert_eq!(states(&reply), ["done", "done", "done"]);
    assert_eq!(fake.logged().last().unwrap(), "close window 3");
    let record = Tasks::at(&place.output).load(task.key()).unwrap();
    assert!(record.claims().all(|(_, state)| state == State::Gone));
    assert_eq!(place.apply(&fake, &scope).await["steps"], json!([]));
}

#[tokio::test]
async fn how_a_window_ended_decides_whether_cleanup_is_finished() {
    let uncertain = || Error::new(Code::Uncertain, "It may have happened").uncertain();
    let cases: Vec<(Result<WindowEnd>, &str, Value, State)> = vec![
        (Ok(WindowEnd::AlreadyGone), "done", Value::Null, State::Gone),
        (
            Ok(WindowEnd::Left(Reason::StillOpen)),
            "kept",
            json!("still-open"),
            State::Kept,
        ),
        (
            Ok(WindowEnd::Left(Reason::PersonUsed)),
            "kept",
            json!("person-used"),
            State::Kept,
        ),
        (
            Err(Error::new(Code::Windows, "No list")),
            "failed",
            json!("helper"),
            State::Made,
        ),
        (Err(uncertain()), "uncertain", Value::Null, State::Made),
    ];
    for (end, state, reason, claim) in cases {
        let place = Place::new();
        let key = session("ending");
        let task = default_task(&key);
        place.claim(&task, Owned::Window(window(3)));
        let fake = Fake::at(&place.root);
        fake.windows.borrow_mut().insert(3, end);
        let reply = place.apply(&fake, &own(&key)).await;
        assert_eq!(states(&reply), [state]);
        assert_eq!(reply["steps"][0]["reason"], reason);
        assert_eq!(reply["ok"], ["done", "kept"].contains(&state), "{state}");
        assert_eq!(reply["uncertain"] == true, state == "uncertain");
        let record = Tasks::at(&place.output).load(task.key()).unwrap();
        assert!(
            record.claims().all(|(_, found)| found == claim),
            "{state}: {record:?}"
        );
    }
}

#[tokio::test]
async fn a_window_left_open_is_listed_while_its_browser_runs_and_never_closed_again() {
    let place = Place::new();
    let key = session("left-open");
    place.claim(&default_task(&key), Owned::Window(window(3)));
    let fake = Fake::at(&place.root);
    fake.windows
        .borrow_mut()
        .insert(3, Ok(WindowEnd::Left(Reason::StillOpen)));
    place.apply(&fake, &own(&key)).await;

    fake.running(
        812,
        "Google Chrome",
        "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
    );
    let again = place.apply(&fake, &own(&key)).await;
    assert_eq!(again["steps"], json!([]));
    assert_eq!(
        again["left"],
        json!([{"app": "Google Chrome", "window": 3,
            "why": "a browser window an earlier cleanup left open"}])
    );
    assert_eq!(fake.logged(), ["close window 3"], "once only");

    fake.apps.borrow_mut().clear();
    assert_eq!(place.apply(&fake, &own(&key)).await["left"], json!([]));
}

#[tokio::test]
async fn a_stop_leaves_the_window_for_the_next_cleanup() {
    let place = Place::new();
    let key = session("stopped");
    place.claim(&default_task(&key), Owned::Window(window(3)));
    let fake = Fake::at(&place.root);
    fake.stopped.set(true);
    assert_eq!(states(&place.apply(&fake, &own(&key)).await), ["blocked"]);
    assert!(fake.logged().is_empty());
    fake.stopped.set(false);
    assert_eq!(states(&place.apply(&fake, &own(&key)).await), ["done"]);
}

fn acknowledged() -> Value {
    json!({"ok": true, "performed": 1, "mechanism": "accessibility",
        "verification": "not-checked"})
}

struct Scene {
    window: BrowserWindow,
    all: Vec<i64>,
    shown: Vec<i64>,
    after: Vec<i64>,
    starts: Value,
    apart: f64,
    pressed: Value,
    row: Option<Value>,
    controlled: Option<&'static str>,
}

impl Default for Scene {
    fn default() -> Self {
        Self {
            window: window(3),
            all: vec![1, 3],
            shown: vec![1, 3],
            after: vec![1],
            starts: json!({"812": [5, 6]}),
            apart: 10.0,
            pressed: acknowledged(),
            row: None,
            controlled: None,
        }
    }
}

impl Scene {
    fn frame(&self, number: i64) -> Value {
        json!({"x": self.apart * number as f64, "y": 0, "width": 500, "height": 400})
    }

    fn list(&self, numbers: &[i64]) -> Value {
        let windows: Vec<Value> = numbers
            .iter()
            .map(|number| {
                json!({"number": number, "pid": 812, "owner": "Google Chrome", "title": null,
                    "layer": 0, "alpha": 1.0, "bounds": self.frame(*number)})
            })
            .collect();
        json!({"ok": true, "windows": windows, "starts": self.starts})
    }

    async fn close(self) -> (Result<WindowEnd>, Vec<Value>) {
        let folder = tempfile::tempdir().unwrap();
        let (client, helper) = Helper::client(folder.path(), UID);
        let helper = helper.serving_input(
            &client,
            &[LOOKS, ELEMENT_ACTIONS, FOCUS_APP, FOCUS_DOCK, FOCUS_WINDOW],
        );
        if let Some(row) = &self.row {
            fs::write(
                client.output_dir().unwrap().join(activity_log::FILE),
                format!("{row}\n"),
            )
            .unwrap();
        }
        if let Some(at) = self.controlled {
            fs::write(client.output_dir().unwrap().join(used::PERSON_CONTROL), at).unwrap();
        }
        let ownership = client.controller.acquire(false).unwrap();
        let mut sent = Vec::new();
        let hands = Live::acting(&client, &ownership, false, false);
        let end = helper
            .serve(
                hands.close_window(&self.window, 1000, &session("own")),
                |request| {
                    Some(match request["op"].as_str().unwrap() {
                        "all-windows" => self.list(&self.all),
                        "windows" if sent.is_empty() => self.list(&self.shown),
                        "windows" => self.list(&self.after),
                        "elements" => {
                            let buttons: Vec<Value> = self
                                .shown
                                .iter()
                                .map(|number| {
                                    json!({"index": number * 10, "depth": 1, "role": "AXButton",
                                        "subrole": "AXCloseButton", "window": self.frame(*number)})
                                })
                                .collect();
                            json!({"ok": true, "look": "8123abc", "elements": buttons,
                                "truncated": false})
                        }
                        "acquire" | "release" => json!({"ok": true}),
                        "input" => {
                            sent.push(request.clone());
                            let mut reply = self.pressed.clone();
                            reply["expect"] = request["expect"].clone();
                            reply
                        }
                        _ => completed(""),
                    })
                },
            )
            .await;
        (end, sent)
    }
}

#[tokio::test]
async fn the_window_is_closed_by_its_own_close_button() {
    let (end, sent) = Scene {
        controlled: Some("999"),
        ..Scene::default()
    }
    .close()
    .await;
    assert_eq!(end.unwrap(), WindowEnd::Closed);
    assert_eq!(sent.len(), 1);
    assert_eq!(
        sent[0]["actions"],
        json!([{"type": "press", "ref": "8123abc.30"}])
    );
    assert_eq!(
        sent[0]["expect"],
        json!({"pid": 812, "start": [5, 6], "window": 3})
    );
}

#[tokio::test]
async fn a_window_that_is_gone_or_anothers_by_now_is_never_pressed() {
    for (why, scene, expected) in [
        (
            "closed since",
            Scene {
                all: vec![1],
                ..Scene::default()
            },
            WindowEnd::AlreadyGone,
        ),
        (
            "its process was replaced",
            Scene {
                starts: json!({"812": [9, 9]}),
                ..Scene::default()
            },
            WindowEnd::AlreadyGone,
        ),
        (
            "the helper logged in again",
            Scene {
                window: BrowserWindow {
                    security_session_id: 41,
                    ..window(3)
                },
                ..Scene::default()
            },
            WindowEnd::AlreadyGone,
        ),
        (
            "minimised",
            Scene {
                shown: vec![1],
                ..Scene::default()
            },
            WindowEnd::Left(Reason::Hidden),
        ),
        (
            "two windows in one place",
            Scene {
                apart: 0.0,
                ..Scene::default()
            },
            WindowEnd::Left(Reason::StillOpen),
        ),
        (
            "the person used it",
            Scene {
                row: Some(json!({"at": "2000000000", "operation": "input", "actor": "viewer"})),
                ..Scene::default()
            },
            WindowEnd::Left(Reason::PersonUsed),
        ),
        (
            "the person took control and only looked",
            Scene {
                controlled: Some("1000"),
                ..Scene::default()
            },
            WindowEnd::Left(Reason::PersonUsed),
        ),
        (
            "nobody can tell when the person had control",
            Scene {
                controlled: Some("soon"),
                ..Scene::default()
            },
            WindowEnd::Left(Reason::UseUnknown),
        ),
        (
            "a log without times",
            Scene {
                row: Some(json!({"operation": "input"})),
                ..Scene::default()
            },
            WindowEnd::Left(Reason::UseUnknown),
        ),
    ] {
        let (end, sent) = scene.close().await;
        assert_eq!(end.unwrap(), expected, "{why}");
        assert!(sent.is_empty(), "{why}");
    }
}

#[tokio::test]
async fn a_window_whose_process_cannot_be_read_is_neither_gone_nor_pressed() {
    let (end, sent) = Scene {
        starts: json!({}),
        ..Scene::default()
    }
    .close()
    .await;
    assert!(!end.unwrap_err().uncertain);
    assert!(sent.is_empty());
}

#[tokio::test]
async fn a_page_that_asks_first_keeps_its_window() {
    for pressed in [
        acknowledged(),
        json!({"ok": false, "code": "focus-changed", "reason": "sheet", "uncertain": false,
            "performed": 0, "error": "A sheet is in the way"}),
    ] {
        let (end, sent) = Scene {
            after: vec![1, 3],
            pressed,
            ..Scene::default()
        }
        .close()
        .await;
        assert_eq!(end.unwrap(), WindowEnd::Left(Reason::StillOpen));
        assert_eq!(sent.len(), 1, "pressed once, never forced");
    }
}

#[tokio::test]
async fn a_press_the_browser_did_not_acknowledge_stays_uncertain() {
    let (end, sent) = Scene {
        pressed: json!({"ok": false, "code": "uncertain", "uncertain": true, "performed": 0,
            "error": "The app did not acknowledge the action; it may have happened"}),
        ..Scene::default()
    }
    .close()
    .await;
    assert!(end.unwrap_err().uncertain);
    assert_eq!(sent.len(), 1);
}
