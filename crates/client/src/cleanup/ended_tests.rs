use super::*;

#[test]
fn every_outcome_moves_a_standing_to_its_next_state() {
    let now = 1_000_000_000;
    let minutes = |minutes: u64| minutes * 60 * 1000;
    let waiting = |why: &str| Standing::Waiting { why: why.into() };
    let failed = |times, pause, why: &str| Standing::Failed {
        times,
        next: now + minutes(pause),
        why: why.into(),
    };
    let wait = || CameTo::MustWait("busy".into());
    let fail = || CameTo::Failed("broken".into());

    let table = [
        (None, CameTo::Undone, None),
        (None, wait(), Some(waiting("busy"))),
        (None, fail(), Some(failed(1, 5, "broken"))),
        (Some(waiting("old")), CameTo::Undone, None),
        (Some(waiting("old")), wait(), Some(waiting("busy"))),
        (Some(waiting("old")), fail(), Some(failed(1, 5, "broken"))),
        (Some(failed(1, 0, "old")), CameTo::Undone, None),
        (Some(failed(1, 0, "old")), wait(), Some(failed(1, 0, "old"))),
        (
            Some(failed(1, 0, "old")),
            fail(),
            Some(failed(2, 10, "broken")),
        ),
        (
            Some(failed(2, 0, "old")),
            fail(),
            Some(failed(3, 20, "broken")),
        ),
        (
            Some(failed(40, 0, "old")),
            fail(),
            Some(failed(41, 60, "broken")),
        ),
    ];
    for (before, came_to, after) in table {
        let case = format!("{before:?} then {came_to:?}");
        assert_eq!(Standing::after(before, came_to, now), after, "{case}");
    }

    assert!(waiting("busy").due(now));
    assert!(failed(1, 0, "broken").due(now));
    assert!(!failed(1, 5, "broken").due(now));
    assert!(failed(1, 61, "broken").due(now), "the clock went back");
}

#[tokio::test]
async fn undoing_by_itself_never_quits_an_app_or_removes_an_install() {
    use super::super::{
        live::Live,
        run::{Hands, Quitted},
    };
    let folder = tempfile::tempdir().unwrap();
    let client = crate::test_support::client(folder.path());
    let ownership = client.controller.acquire(false).unwrap();
    let hands = Live::acting(&client, &ownership, false, true);
    let app = crate::app_selection::Process {
        pid: 7,
        executable: "/Applications/Probe.app/Contents/MacOS/Probe".into(),
        name: "Probe".into(),
        protected: false,
        within: None,
    };
    let quit = hands.quit(&[app], &[], &[]).await.unwrap();
    assert!(matches!(quit, Quitted::TimedOut(why) if why.starts_with("Probe still runs")));
    let install = backstage_core::files::Token::default();
    let removed = hands.remove_install(&install).await.unwrap();
    assert!(matches!(
        removed,
        crate::environment::RemovalReply::Unfinished(_)
    ));
}
