use super::*;
use crate::{
    client::{
        Client,
        tests::{answering, native_client},
    },
    test_support::{end_group, leftover_group},
};
use backstage_control::Controller;
use backstage_core::process::{self, Group};
use serde_json::json;
use std::sync::{Arc, Mutex};
use tokio::net::UnixListener;

struct Service(Arc<Mutex<Vec<Value>>>);

impl Service {
    fn on(
        client: &Client,
        replies: impl Fn(usize, &Value) -> Value + Send + Sync + 'static,
    ) -> Self {
        let path = client.config.input_socket.clone();
        std::fs::remove_file(&path).unwrap();
        let listener = std::os::unix::net::UnixListener::bind(&path).unwrap();
        listener.set_nonblocking(true).unwrap();
        let asked = Arc::new(Mutex::new(0));
        let heard = Arc::new(Mutex::new(Vec::new()));
        let noted = heard.clone();
        std::thread::spawn(move || {
            tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap()
                .block_on(async {
                    answering(UnixListener::from_std(listener).unwrap(), move |request| {
                        let mut asked = asked.lock().unwrap();
                        *asked += 1;
                        noted.lock().unwrap().push(request.clone());
                        replies(*asked, request)
                    });
                    std::future::pending::<()>().await;
                });
        });
        Self(heard)
    }

    fn asked(&self) -> usize {
        self.0.lock().unwrap().len()
    }
}

fn left_by_a_killed_agent(client: &Client) -> String {
    let claim = client.controller.quarantine().unwrap();
    claim.generation().to_owned()
}

fn done(reply: Value) -> Value {
    json!({"ok": true, "outcome": "done", "reply": reply})
}

#[tokio::test]
async fn the_next_agent_goes_on_when_the_helper_knows_what_a_killed_one_did() {
    let gone = Group {
        id: i32::MAX,
        leader: None,
    };
    let known = [
        json!({"ok": true, "performed": 1}),
        json!({"ok": false, "code": "focus", "error": "Another app is in front"}),
        json!({"ok": false, "code": "transport", "error": "The client went away",
            "uncertain": true, "ended": true, "boot": "this boot", "group": gone}),
        json!({"ok": true, "timedOut": false, "exitCode": 0, "boot": "this boot", "group": gone}),
    ];
    for reply in known {
        let (_dir, client, _listener, _session) = native_client();
        let change = left_by_a_killed_agent(&client);
        let next = client.asking(client.controller.clone());
        assert_eq!(
            client.controller.acquire(false).unwrap_err().code,
            "uncertain"
        );

        let said = reply.clone();
        let service = Service::on(&client, move |_, _| done(said.clone()));
        assert!(next.acquire(false).is_ok(), "{reply}");
        assert!(next.pending().unwrap().is_empty());
        assert_eq!(
            service.0.lock().unwrap()[0],
            json!({"op": "outcome", "change": change})
        );
    }
}

#[tokio::test]
async fn an_action_the_helper_cannot_account_for_still_waits_for_recovery() {
    let unknown = [
        json!({"ok": true, "outcome": "unknown"}),
        json!({"ok": false, "code": "bad-request", "error": "Unknown operation"}),
        done(json!({"ok": false, "code": "cancelled", "error": "cut", "uncertain": true})),
        done(json!({"ok": true, "timedOut": false, "exitCode": 0})),
        done(json!({"ok": true, "timedOut": false, "exitCode": 0, "pid": i32::MAX})),
    ];
    for answer in unknown {
        let (_dir, client, _listener, _session) = native_client();
        let change = left_by_a_killed_agent(&client);
        let next = client.asking(client.controller.clone());
        let said = answer.clone();
        let _service = Service::on(&client, move |_, _| said.clone());
        assert_eq!(
            next.acquire(false).unwrap_err().code,
            "uncertain",
            "{answer}"
        );
        assert_eq!(next.pending().unwrap(), [change]);
    }
}

#[tokio::test]
async fn the_next_agent_waits_for_a_killed_agents_action_to_end() {
    let (_dir, client, _listener, _session) = native_client();
    left_by_a_killed_agent(&client);
    let next = client.asking(client.controller.clone());
    let service = Service::on(&client, |asked, _| {
        if asked < 4 {
            json!({"ok": true, "outcome": "running"})
        } else {
            done(json!({"ok": true, "performed": 1}))
        }
    });
    assert!(next.acquire(false).is_ok());
    assert_eq!(service.asked(), 4);
}

#[tokio::test]
async fn an_action_still_under_way_is_never_asked_about() {
    let (_dir, client, _listener, _session) = native_client();
    let acting = client.controller.quarantine().unwrap();
    let next = client.asking(client.controller.clone());
    let service = Service::on(&client, |_, _| done(json!({"ok": true, "performed": 1})));
    assert!(next.acquire(false).is_err());
    assert_eq!(next.pending().unwrap(), [acting.generation()]);
    assert_eq!(service.asked(), 0);
}

#[tokio::test]
async fn work_a_killed_agents_command_left_running_is_still_noted() {
    let this_boot = process::boot().unwrap();
    for (boot, kept) in [(this_boot.as_str(), true), ("an earlier boot", false)] {
        let (dir, mut client, _listener, _session) = native_client();
        client.controller = Controller::at(client.config.helper_uid, &dir.path().join("state"));
        left_by_a_killed_agent(&client);
        let next = client.asking(client.controller.clone());
        let group = leftover_group();
        let reply = json!({"ok": true, "timedOut": false, "exitCode": 0, "boot": boot,
            "group": Group::now(group).unwrap()});
        let _service = Service::on(&client, move |_, _| done(reply.clone()));
        let went_on = next.acquire(false).is_ok();
        let noted = std::fs::read_to_string(next.run_groups_path()).unwrap_or_default();
        end_group(group);
        assert!(went_on);
        assert_eq!(noted.contains(&group.to_string()), kept, "{noted}");
    }
}

#[tokio::test]
async fn a_click_goes_by_the_name_its_claim_was_noted_under() {
    let (_dir, client, listener, session) = native_client();
    let (seen, at_input) = (Arc::new(Mutex::new(Vec::new())), client.controller.clone());
    let noted = seen.clone();
    let _heard = answering(listener, move |request| {
        if request["op"] == "input" {
            noted
                .lock()
                .unwrap()
                .push((request["change"].clone(), at_input.pending().unwrap()));
        }
        json!({"ok": true, "performed": 1, "released": true})
    });
    let press = json!([{"type": "key", "key": "a"}]);
    client
        .input_in_session(
            backstage_core::actions::Batch::decode(&press).unwrap(),
            None,
            None,
            None,
            &session,
        )
        .await
        .unwrap();
    let seen = seen.lock().unwrap();
    assert_eq!(seen.len(), 1);
    assert_eq!(json!(seen[0].1), json!([seen[0].0]));
}
