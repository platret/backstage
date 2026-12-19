use std::{
    fs::OpenOptions,
    io::ErrorKind,
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};
use tokio::{
    net::UnixStream,
    process::Command,
    time::{Instant, sleep},
};

const CHECK: Duration = Duration::from_secs(1);
const READY: Duration = Duration::from_secs(6);
const READY_CHECK: Duration = Duration::from_millis(100);
const STARTS: usize = 3;
const STARTS_WITHIN: Duration = Duration::from_secs(600);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    Fine,
    Suspect,
    Died,
    Unstarted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Event {
    Listening,
    Closed,
    Refused,
    StartFailed,
}

impl State {
    fn next(self, event: Event) -> Self {
        match (self, event) {
            (_, Event::Listening) => Self::Fine,
            (_, Event::StartFailed) | (Self::Unstarted, _) => Self::Unstarted,
            (_, Event::Closed) => Self::Fine,
            (Self::Fine, Event::Refused) => Self::Suspect,
            (Self::Suspect | Self::Died, Event::Refused) => Self::Died,
        }
    }

    fn needs_start(self) -> bool {
        matches!(self, Self::Died | Self::Unstarted)
    }
}

async fn look(socket: &Path) -> Option<Event> {
    match UnixStream::connect(socket).await {
        Ok(_) => Some(Event::Listening),
        Err(error) => match error.kind() {
            ErrorKind::NotFound => Some(Event::Closed),
            ErrorKind::ConnectionRefused => Some(Event::Refused),
            _ => None,
        },
    }
}

async fn came_up(socket: &Path) -> Event {
    let started = Instant::now();
    while started.elapsed() < READY {
        if look(socket).await == Some(Event::Listening) {
            return Event::Listening;
        }
        sleep(READY_CHECK).await;
    }
    Event::StartFailed
}

pub(super) async fn keep_running(
    socket: PathBuf,
    may_start: impl Fn() -> bool,
    start: impl Fn() -> std::io::Result<()>,
) {
    let mut state = State::Fine;
    let mut starts = Vec::new();
    loop {
        sleep(CHECK).await;
        let Some(event) = look(&socket).await else {
            continue;
        };
        state = state.next(event);
        starts.retain(|at: &Instant| at.elapsed() < STARTS_WITHIN);
        if !state.needs_start() || starts.len() >= STARTS || !may_start() {
            continue;
        }
        starts.push(Instant::now());
        eprintln!(
            "The input service ended unexpectedly; starting it again ({} of {STARTS} tries)",
            starts.len()
        );
        if let Err(error) = start() {
            eprintln!("The input service could not be started: {error}");
        }
        state = state.next(came_up(&socket).await);
    }
}

pub(super) fn start(
    uid: u32,
    controller_uid: u32,
    home: &Path,
    socket: &Path,
) -> std::io::Result<()> {
    let log = OpenOptions::new()
        .create(true)
        .append(true)
        .mode(0o600)
        .open(home.join("Library/Logs/Backstage-input.log"))?;
    let mut command = Command::new(std::env::current_exe()?);
    command
        .arg("input-service")
        .args(["--uid", &uid.to_string()])
        .args(["--controller-uid", &controller_uid.to_string()])
        .arg("--socket")
        .arg(socket)
        .current_dir(home)
        .stdin(Stdio::null())
        .stdout(log.try_clone()?)
        .stderr(log)
        .process_group(0);
    backstage_core::spawn::spawn_async(&mut command).map(drop)
}

#[cfg(test)]
#[path = "input_service_tests.rs"]
mod tests;
