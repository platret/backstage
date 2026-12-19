use super::*;
use crate::host_session::Host;
use serde_json::{Value, json};

#[test]
fn a_window_is_left_to_whoever_may_have_used_it_since() {
    let window = BrowserWindow {
        app: "Google Chrome".into(),
        bundle_id: "com.google.Chrome".into(),
        pid: 812,
        start: [5, 6],
        security_session_id: 42,
        number: 3,
    };
    let key = Key::of(Host::Codex, "own");
    let chrome = "com.google.Chrome";
    let person = Some(Reason::PersonUsed);
    let session = Some(Reason::SessionUsed);
    let cases: Vec<(&str, Vec<Value>, Option<Reason>)> = vec![
        ("nothing", vec![], None),
        (
            "its own session",
            vec![json!({"operation": "input", "session": key, "bundleId": chrome, "window": 3})],
            None,
        ),
        (
            "the person's input",
            vec![json!({"operation": "input", "actor": "viewer"})],
            person,
        ),
        (
            "the person's page",
            vec![json!({"operation": "run", "actor": "viewer", "verb": "open"})],
            person,
        ),
        (
            "the person's cleanup of another window",
            vec![json!({"operation": "input", "actor": "viewer", "window": 4})],
            None,
        ),
        (
            "another session in this window",
            vec![json!({"operation": "input", "session": "b", "bundleId": chrome, "window": 3})],
            session,
        ),
        (
            "another session in another window",
            vec![json!({"operation": "input", "session": "b", "bundleId": chrome, "window": 4})],
            None,
        ),
        (
            "another session somewhere in the browser",
            vec![json!({"operation": "input", "session": "b", "bundleId": chrome})],
            session,
        ),
        (
            "another session at a point",
            vec![json!({"operation": "input", "session": "b"})],
            session,
        ),
        (
            "another session in another app",
            vec![
                json!({"operation": "input", "session": "b", "app": "Notes",
                "bundleId": "com.apple.Notes"}),
                json!({"operation": "input", "session": "b", "app": "Notes"}),
            ],
            None,
        ),
        (
            "nobody known",
            vec![json!({"operation": "input", "app": "Google Chrome"})],
            session,
        ),
        (
            "another session's page in its own window",
            vec![
                json!({"operation": "run", "session": "b", "verb": "open", "command": "c1",
                    "app": "Google Chrome"}),
                json!({"operation": "run", "session": "b", "verb": "open", "command": "c1",
                    "app": "Google Chrome", "bundleId": chrome, "window": 4}),
            ],
            None,
        ),
        (
            "another session's page in no known window",
            vec![
                json!({"operation": "run", "session": "b", "verb": "open", "command": "c1",
                "app": "Google Chrome", "bundleId": chrome}),
            ],
            session,
        ),
        (
            "another session's link",
            vec![json!({"operation": "run", "session": "b", "verb": "open-link"})],
            session,
        ),
        (
            "another session's command",
            vec![json!({"operation": "run", "session": "b", "verb": "run"})],
            None,
        ),
        (
            "another session's look",
            vec![json!({"operation": "screenshot", "session": "b"})],
            None,
        ),
    ];
    for (why, rows, expected) in cases {
        let rows: Vec<Row> = rows.iter().map(|row| Row::parse(row).unwrap()).collect();
        assert_eq!(used(&rows, &window, &key), expected, "{why}");
    }
}
