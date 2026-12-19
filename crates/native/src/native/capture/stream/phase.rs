use std::time::Instant;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) enum Phase {
    #[default]
    Idle,
    Preparing {
        generation: u64,
        until: Instant,
    },
    Abandoned {
        generation: u64,
        until: Instant,
    },
    Running {
        generation: u64,
    },
    Stopping {
        generation: u64,
        reopen: bool,
        until: Option<Instant>,
    },
    Ended {
        reopen: bool,
    },
    Quarantined {
        generation: u64,
    },
}

#[derive(Clone, Copy, Debug)]
pub(super) enum Event {
    Prepare { generation: u64, until: Instant },
    Opened { generation: u64 },
    Unopened { generation: u64 },
    Tick(Instant),
    Stop,
    StopAgain,
    Asked { until: Instant },
    Replace,
    StopConfirmed { generation: u64 },
    StopFailed { generation: u64 },
    EndedByMacos { generation: u64 },
    Drained,
}

impl Phase {
    pub(super) fn next(self, event: Event) -> Self {
        match (self, event) {
            (Self::Ended { reopen: true }, Event::Prepare { generation, until }) => {
                Self::Preparing { generation, until }
            }
            (Self::Preparing { generation, .. }, Event::Opened { generation: of })
                if of == generation =>
            {
                Self::Running { generation }
            }
            (Self::Abandoned { generation, .. }, Event::Opened { generation: of })
                if of == generation =>
            {
                Self::Stopping {
                    generation,
                    reopen: false,
                    until: None,
                }
            }
            (
                Self::Preparing { generation, .. } | Self::Abandoned { generation, .. },
                Event::Unopened { generation: of },
            ) if of == generation => Self::Idle,
            (Self::Preparing { until, .. } | Self::Abandoned { until, .. }, Event::Tick(now))
                if now >= until =>
            {
                Self::Idle
            }
            (Self::Idle | Self::Ended { .. }, Event::Stop | Event::StopAgain) => {
                Self::Ended { reopen: false }
            }
            (Self::Idle, Event::Replace) => Self::Ended { reopen: true },
            (
                Self::Preparing { generation, until },
                Event::Stop | Event::StopAgain | Event::Replace,
            ) => Self::Abandoned { generation, until },
            (Self::Running { generation }, Event::Stop | Event::StopAgain)
            | (Self::Quarantined { generation }, Event::StopAgain) => Self::Stopping {
                generation,
                reopen: false,
                until: None,
            },
            (
                Self::Stopping {
                    generation, until, ..
                },
                Event::Stop | Event::StopAgain,
            ) => Self::Stopping {
                generation,
                reopen: false,
                until,
            },
            (Self::Running { generation }, Event::Replace) => Self::Stopping {
                generation,
                reopen: true,
                until: None,
            },
            (
                Self::Stopping {
                    generation,
                    reopen,
                    until: None,
                },
                Event::Asked { until },
            ) => Self::Stopping {
                generation,
                reopen,
                until: Some(until),
            },
            (
                Self::Stopping {
                    generation,
                    until: Some(until),
                    ..
                },
                Event::Tick(now),
            ) if now >= until => Self::Quarantined { generation },
            (
                Self::Stopping {
                    generation, reopen, ..
                },
                Event::StopConfirmed { generation: of } | Event::EndedByMacos { generation: of },
            ) if of == generation => Self::Ended { reopen },
            (Self::Stopping { generation, .. }, Event::StopFailed { generation: of })
                if of == generation =>
            {
                Self::Quarantined { generation }
            }
            (
                Self::Preparing { generation, .. }
                | Self::Abandoned { generation, .. }
                | Self::Running { generation }
                | Self::Quarantined { generation },
                Event::EndedByMacos { generation: of },
            )
            | (Self::Quarantined { generation }, Event::StopConfirmed { generation: of })
                if of == generation =>
            {
                Self::Ended { reopen: false }
            }
            (Self::Ended { reopen: false }, Event::Drained) => Self::Idle,
            (phase, _) => phase,
        }
    }

    pub(super) fn stopping(self) -> bool {
        match self {
            Self::Abandoned { .. } | Self::Quarantined { .. } => true,
            Self::Stopping { reopen, .. } | Self::Ended { reopen } => !reopen,
            Self::Idle | Self::Preparing { .. } | Self::Running { .. } => false,
        }
    }

    pub(super) fn preparing(self) -> bool {
        matches!(self, Self::Preparing { .. })
    }

    pub(super) fn prepares(self, attempt: u64) -> bool {
        matches!(self, Self::Preparing { generation, .. } if generation == attempt)
    }

    pub(super) fn restarting(self) -> bool {
        match self {
            Self::Preparing { .. } => true,
            Self::Stopping { reopen, .. } | Self::Ended { reopen } => reopen,
            Self::Idle
            | Self::Abandoned { .. }
            | Self::Running { .. }
            | Self::Quarantined { .. } => false,
        }
    }
}

#[cfg(test)]
#[path = "phase_tests.rs"]
mod tests;
