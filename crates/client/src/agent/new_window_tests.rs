use super::*;
use serde_json::json;

const START: Start = [100, 1];

fn shown(windows: &[(i64, i64, i64)]) -> Shown {
    let windows: Vec<_> = windows
        .iter()
        .map(|(number, pid, layer)| {
            json!({"number": number, "pid": pid, "owner": null, "title": null, "layer": layer,
                "alpha": 1.0, "bounds": {"x": 0, "y": 0, "width": 100, "height": 100}})
        })
        .collect();
    serde_json::from_value(json!({"windows": windows, "starts": {"7": START, "9": START}})).unwrap()
}

fn listed(apps: &[(u64, &str)]) -> AppList {
    let rows: Vec<_> = apps
        .iter()
        .map(|(pid, id)| json!({"pid": pid, "name": "Google Chrome", "bundleId": id}))
        .collect();
    AppList::decode(json!({"ok": true, "apps": rows, "starts": {"7": START, "8": START}})).unwrap()
}

fn awaited() -> Awaited {
    Awaited {
        browsers: browsers(&listed(&[(7, "com.google.Chrome")]), None).unwrap(),
        before: BTreeSet::from([1, 2]),
    }
}

#[test]
fn only_one_new_window_of_the_browser_is_the_one_that_was_opened() {
    let window = awaited()
        .only_new(&shown(&[(3, 7, 0), (1, 7, 0)]), 42)
        .unwrap();
    assert_eq!(
        window,
        BrowserWindow {
            app: "Google Chrome".into(),
            bundle_id: "com.google.Chrome".into(),
            pid: 7,
            start: START,
            security_session_id: 42,
            number: 3,
        }
    );
    for (why, windows) in [
        ("nothing new", vec![(1, 7, 0)]),
        ("two new ones", vec![(4, 7, 0), (3, 7, 0)]),
        ("an old one shown again", vec![(2, 7, 0), (1, 7, 0)]),
        ("another app's", vec![(3, 9, 0)]),
        ("a menu", vec![(3, 7, 101)]),
    ] {
        assert_eq!(awaited().only_new(&shown(&windows), 42), None, "{why}");
    }
}

#[test]
fn a_window_of_another_process_with_the_browsers_number_is_not_taken() {
    let mut shown = shown(&[(3, 7, 0)]);
    shown.starts.insert(7, [200, 1]);
    assert_eq!(awaited().only_new(&shown, 42), None);
    shown.starts.clear();
    assert_eq!(awaited().only_new(&shown, 42), None);
}

#[test]
fn only_running_browsers_whose_process_is_known_are_watched() {
    let running = listed(&[
        (7, "com.google.Chrome"),
        (8, "com.apple.Safari"),
        (9, "org.mozilla.firefox"),
        (10, "com.apple.TextEdit"),
    ]);
    let pids = |named| browsers(&running, named).map(|found| found.into_keys().collect::<Vec<_>>());

    assert_eq!(pids(None), Some(vec![7, 8]));
    assert_eq!(pids(Some("com.apple.Safari")), Some(vec![8]));
    assert_eq!(pids(Some("com.apple.TextEdit")), None);
    assert_eq!(pids(Some("org.mozilla.firefox")), None);
}
