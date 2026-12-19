use super::*;
use std::time::Duration;

#[test]
fn every_event_moves_every_phase_as_listed() {
    let start = Instant::now();
    let until = start + Duration::from_secs(5);
    let later = until + Duration::from_secs(1);
    let idle = Phase::Idle;
    let preparing = Phase::Preparing {
        generation: 3,
        until,
    };
    let abandoned = Phase::Abandoned {
        generation: 3,
        until,
    };
    let running = Phase::Running { generation: 3 };
    let stopping = Phase::Stopping {
        generation: 3,
        reopen: false,
        until: None,
    };
    let replacing = Phase::Stopping {
        generation: 3,
        reopen: true,
        until: None,
    };
    let asked = Phase::Stopping {
        generation: 3,
        reopen: false,
        until: Some(until),
    };
    let asked_replacing = Phase::Stopping {
        generation: 3,
        reopen: true,
        until: Some(until),
    };
    let ended = Phase::Ended { reopen: false };
    let reopening = Phase::Ended { reopen: true };
    let quarantined = Phase::Quarantined { generation: 3 };
    let next = Phase::Preparing {
        generation: 4,
        until: later,
    };

    let phases = [
        idle,
        preparing,
        abandoned,
        running,
        stopping,
        replacing,
        asked,
        asked_replacing,
        ended,
        reopening,
        quarantined,
    ];
    let table = [
        (
            Event::Prepare {
                generation: 4,
                until: later,
            },
            [
                idle,
                preparing,
                abandoned,
                running,
                stopping,
                replacing,
                asked,
                asked_replacing,
                ended,
                next,
                quarantined,
            ],
        ),
        (
            Event::Opened { generation: 3 },
            [
                idle,
                running,
                stopping,
                running,
                stopping,
                replacing,
                asked,
                asked_replacing,
                ended,
                reopening,
                quarantined,
            ],
        ),
        (
            Event::Unopened { generation: 3 },
            [
                idle,
                idle,
                idle,
                running,
                stopping,
                replacing,
                asked,
                asked_replacing,
                ended,
                reopening,
                quarantined,
            ],
        ),
        (Event::Tick(start), phases),
        (
            Event::Tick(until),
            [
                idle,
                idle,
                idle,
                running,
                stopping,
                replacing,
                quarantined,
                quarantined,
                ended,
                reopening,
                quarantined,
            ],
        ),
        (
            Event::Stop,
            [
                ended,
                abandoned,
                abandoned,
                stopping,
                stopping,
                stopping,
                asked,
                asked,
                ended,
                ended,
                quarantined,
            ],
        ),
        (
            Event::StopAgain,
            [
                ended, abandoned, abandoned, stopping, stopping, stopping, asked, asked, ended,
                ended, stopping,
            ],
        ),
        (
            Event::Asked { until: later },
            [
                idle,
                preparing,
                abandoned,
                running,
                Phase::Stopping {
                    generation: 3,
                    reopen: false,
                    until: Some(later),
                },
                Phase::Stopping {
                    generation: 3,
                    reopen: true,
                    until: Some(later),
                },
                asked,
                asked_replacing,
                ended,
                reopening,
                quarantined,
            ],
        ),
        (
            Event::Replace,
            [
                reopening,
                abandoned,
                abandoned,
                replacing,
                stopping,
                replacing,
                asked,
                asked_replacing,
                ended,
                reopening,
                quarantined,
            ],
        ),
        (
            Event::StopConfirmed { generation: 3 },
            [
                idle, preparing, abandoned, running, ended, reopening, ended, reopening, ended,
                reopening, ended,
            ],
        ),
        (
            Event::StopFailed { generation: 3 },
            [
                idle,
                preparing,
                abandoned,
                running,
                quarantined,
                quarantined,
                quarantined,
                quarantined,
                ended,
                reopening,
                quarantined,
            ],
        ),
        (
            Event::EndedByMacos { generation: 3 },
            [
                idle, ended, ended, ended, ended, reopening, ended, reopening, ended, reopening,
                ended,
            ],
        ),
        (
            Event::Drained,
            [
                idle,
                preparing,
                abandoned,
                running,
                stopping,
                replacing,
                asked,
                asked_replacing,
                idle,
                reopening,
                quarantined,
            ],
        ),
    ];
    for (event, expected) in table {
        for (phase, expected) in phases.into_iter().zip(expected) {
            assert_eq!(phase.next(event), expected, "{phase:?} on {event:?}");
        }
    }

    for event in [
        Event::Opened { generation: 2 },
        Event::Unopened { generation: 2 },
        Event::StopConfirmed { generation: 2 },
        Event::StopFailed { generation: 2 },
        Event::EndedByMacos { generation: 2 },
    ] {
        for phase in phases {
            assert_eq!(
                phase.next(event),
                phase,
                "{event:?} is of an earlier stream"
            );
        }
    }

    let answers = [
        (idle, (false, false)),
        (preparing, (false, true)),
        (abandoned, (true, false)),
        (running, (false, false)),
        (stopping, (true, false)),
        (replacing, (false, true)),
        (asked, (true, false)),
        (asked_replacing, (false, true)),
        (ended, (true, false)),
        (reopening, (false, true)),
        (quarantined, (true, false)),
    ];
    for (phase, expected) in answers {
        assert_eq!(
            (phase.stopping(), phase.restarting()),
            expected,
            "{phase:?}"
        );
        assert_eq!(phase.preparing(), phase == preparing);
        assert_eq!(phase.prepares(3), phase == preparing);
        assert!(!phase.prepares(2));
    }
}
