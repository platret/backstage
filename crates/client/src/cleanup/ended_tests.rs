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
}
