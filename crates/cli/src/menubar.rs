//! The macOS app: the Swift package in app/, whose BackstageApp executable
//! draws the menu bar, the viewer and the setup window. Backstage.app ships it
//! signed beside this executable; a development checkout builds the package
//! with SwiftPM. It renders the local viewer's status and frame and
//! runs `backstage` commands; it reaches nothing else. The capability URL
//! travels on its stdin, never in argv, and closing stdin makes it quit.
use crate::viewer::{MenuBar, Presence};
use backstage_core::{
    app_bundle::{APP_EXECUTABLE, INSTALL_COMMAND, LOGIN_JOB, checkout, shipped_app},
    error::{Code, Error, Result},
    name::first_line,
};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};
use tokio::{
    io::AsyncWriteExt,
    process::{Child, ChildStdin, Command},
};

/// Whether this process is the menu bar's login agent, which serves the
/// menu bar itself rather than starting it.
pub fn started_at_login() -> bool {
    std::env::var("XPC_SERVICE_NAME").is_ok_and(|job| job == LOGIN_JOB)
}

/// Hold the place of the menu bar whose records `output` keeps, for as
/// long as it serves: one menu bar serves them, on whatever port. None
/// while another holds it.
///
/// # Errors
///
/// Returns the failure to open or lock its lock file.
pub(crate) fn alone(output: &Path) -> Result<Option<backstage_core::files::LockFile>> {
    let lock = backstage_core::files::open_lock(&output.join("menubar-serve.lock"))?;
    match fs2::FileExt::try_lock_exclusive(&lock.0) {
        Ok(()) => Ok(Some(lock)),
        Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => Ok(None),
        Err(error) => Err(error.into()),
    }
}

pub async fn start(config: &Path, port: Option<u16>, output: &Path) -> Result<(bool, i32)> {
    let (already, bar) = launch(config, port, output).await?;
    Ok((already, bar.process.pid))
}

/// Start the menu bar unless it runs already: whether it did, and its
/// private record. It takes a free port unless `port` names one. One start
/// runs at a time; a start that fails is stopped, never left half-running.
///
/// # Errors
///
/// Returns configuration, lock, spawn, readiness or cleanup failures. Cancellation keeps
/// the startup worker responsible for its child; unknown termination retains exclusion.
pub(crate) async fn launch(
    config: &Path,
    port: Option<u16>,
    output: &Path,
) -> Result<(bool, MenuBar)> {
    launch_startup(Startup {
        config: config.to_owned(),
        output: output.to_owned(),
        port,
        lock: None,
        child: None,
        child_identity_lost: false,
        #[cfg(test)]
        test: None,
    })
    .await
}

async fn launch_startup(startup: Startup) -> Result<(bool, MenuBar)> {
    let (ready, result) = tokio::sync::oneshot::channel();
    let (accept, accepted) = std::sync::mpsc::channel();
    let worker = tokio::task::spawn_blocking(move || startup.run(ready, accepted));
    match result.await {
        Ok(result) => {
            let running = result?;
            accept.send(()).map_err(|_| startup_worker_failed())?;
            // Acceptance and return have no cancellation point between them.
            // The worker only relinquishes the child after receiving acceptance.
            Ok(running)
        }
        Err(_) => {
            // Observe an unexpected worker failure; its panic text is private.
            match worker.await {
                Ok(()) => Err(startup_worker_failed()),
                Err(error) => Err(startup_worker_failed().with_source(error)),
            }
        }
    }
}

fn startup_worker_failed() -> Error {
    Error::new(Code::Menubar, "The menu bar start worker stopped")
}

type Ready = tokio::sync::oneshot::Sender<Result<(bool, MenuBar)>>;

/// One blocking worker owns files, the start lock, probes and the unreaped
/// child. Lock -> child is the only acquisition order; no runtime worker
/// waits on storage or process cleanup.
struct Startup {
    config: PathBuf,
    output: PathBuf,
    port: Option<u16>,
    lock: Option<backstage_core::files::LockFile>,
    child: Option<std::process::Child>,
    child_identity_lost: bool,
    #[cfg(test)]
    test: Option<tests::StartupTest>,
}

impl Startup {
    fn run(mut self, ready: Ready, accepted: std::sync::mpsc::Receiver<()>) {
        let prepared =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| self.prepare(&ready)))
                .unwrap_or_else(|_| Err(startup_worker_failed()));
        let (mut reply, primary) = match prepared {
            Ok(running) => {
                if ready.send(Ok(running)).is_ok() && accepted.recv().is_ok() {
                    // The accepted service intentionally outlives its launcher.
                    self.child.take();
                    return;
                }
                (None, startup_cancelled())
            }
            Err(error) => (Some(ready), error),
        };

        match self.cleanup() {
            Ok(()) => {
                if let Some(reply) = reply.take() {
                    // Cleanup is complete even when the caller has disappeared.
                    let _ = reply.send(Err(primary));
                }
            }
            Err(cleanup) => {
                if let Some(reply) = reply.take() {
                    let error = Error::new(
                        primary.code,
                        format!(
                            "The menu bar did not start; termination of process {} is unknown",
                            cleanup.pid
                        ),
                    )
                    .uncertain()
                    .with_source(StartupFailure { primary, cleanup });
                    // A missing receiver never releases the pending child or lock.
                    let _ = reply.send(Err(error));
                }
                // Keep the Child and exclusion until a checked reap. ECHILD loses
                // signal authority permanently; its numeric PID may be reused.
                // Even after reporting uncertainty, this worker owns recovery.
                loop {
                    std::thread::sleep(Duration::from_millis(100));
                    if self.cleanup().is_ok() {
                        break;
                    }
                }
            }
        }
    }

    fn prepare(&mut self, ready: &Ready) -> Result<(bool, MenuBar)> {
        self.lock = Some(self.starting(ready)?);
        if let Some(running) = self.serving() {
            return Ok((true, running.serves(self.port)?));
        }
        self.check(ready, "before spawn")?;
        let log_path = self.output.join("menubar.log");
        let log = fs::File::create(&log_path)?;
        let mut command = std::process::Command::new(std::env::current_exe()?);
        #[cfg(test)]
        if let Some(test) = &mut self.test {
            command = test.command.take().unwrap();
        }
        self.child = Some(backstage_core::spawn::spawn(
            command
                .arg("menubar")
                .arg("--serve")
                .args(self.port.map(|port| format!("--port={port}")))
                .arg("--config")
                .arg(fs::canonicalize(&self.config)?)
                .env("BACKSTAGE_JSON", "1")
                .stdin(Stdio::null())
                .stdout(log.try_clone()?)
                .stderr(log),
        )?);
        let pid = self
            .child
            .as_ref()
            .and_then(|child| i32::try_from(child.id()).ok());
        let timeout = Duration::from_secs(20);
        #[cfg(test)]
        let timeout = self.test.as_ref().map_or(timeout, |test| test.timeout);
        let deadline = std::time::Instant::now() + timeout;
        self.check(ready, "after spawn")?;

        loop {
            self.check(ready, "before readiness")?;
            if let Some(status) = self.poll()? {
                return self.exited(status, &log_path, ready);
            }
            if let Some(running) = self
                .serving()
                .filter(|running| Some(running.process.pid) == pid)
            {
                self.check(ready, "after readiness")?;
                return Ok((false, running));
            }
            if std::time::Instant::now() >= deadline {
                return Err(Error::new(
                    Code::Menubar,
                    format!(
                        "The menu bar did not start in time; see {}",
                        log_path.display()
                    ),
                ));
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    fn exited(
        &mut self,
        status: std::process::ExitStatus,
        log: &Path,
        ready: &Ready,
    ) -> Result<(bool, MenuBar)> {
        // Only these fields of the serving process's last reply decide a
        // failed start; one of another shape says nothing.
        let reply = last_reply(log).unwrap_or_default();
        let code = reply["code"]
            .as_str()
            .and_then(Code::parse)
            .unwrap_or(Code::Menubar);
        let already = status.success() && reply["alreadyRunning"] == true;

        // A competing menu bar can hold its place before its record appears.
        if already {
            for _ in 0..25 {
                self.check(ready, "waiting for another's record")?;
                if let Some(running) = self.serving() {
                    return Ok((true, running.serves(self.port)?));
                }
                std::thread::sleep(Duration::from_millis(200));
            }
        }
        let reason = if already {
            "another menu bar is starting but has not said where it serves".to_owned()
        } else {
            reply["error"].as_str().map_or_else(
                || format!("it stopped; see {}", log.display()),
                str::to_owned,
            )
        };
        Err(Error::new(
            code,
            format!("The menu bar did not start: {reason}"),
        ))
    }

    fn check(&mut self, ready: &Ready, point: &str) -> Result<()> {
        self.operation(point)?;
        if ready.is_closed() {
            return Err(startup_cancelled());
        }
        Ok(())
    }

    fn serving(&mut self) -> Option<MenuBar> {
        #[cfg(test)]
        if let Some(test) = &mut self.test
            && let Some(probe) = &mut test.probe
        {
            return probe(self.child.as_ref().map(std::process::Child::id));
        }
        crate::viewer::menu_bar(&self.output).alive()
    }

    fn poll(&mut self) -> std::io::Result<Option<std::process::ExitStatus>> {
        let result = self.operation("poll").and_then(|()| {
            self.child
                .as_mut()
                .map_or(Ok(None), |child| child.try_wait())
        });
        self.noting_lost_child(result)
    }

    /// `result`, remembering a child that can no longer be told from
    /// whatever reuses its process ID.
    fn noting_lost_child<T>(&mut self, result: std::io::Result<T>) -> std::io::Result<T> {
        if result
            .as_ref()
            .is_err_and(|error| error.raw_os_error() == Some(libc::ECHILD))
        {
            self.child_identity_lost = true;
        }
        result
    }

    fn cleanup(&mut self) -> std::result::Result<(), CleanupFailure> {
        let Some(pid) = self.child.as_ref().map(std::process::Child::id) else {
            return Ok(());
        };
        if self.child_identity_lost {
            return Err(CleanupFailure {
                pid,
                kill: None,
                wait: std::io::Error::from_raw_os_error(libc::ECHILD),
            });
        }
        let killed = self.kill();
        // Never perform a blocking wait after a failed kill. A failed signal
        // alone says nothing about whether the child ended.
        let waited = if killed.is_ok() {
            self.wait()
        } else {
            self.poll().and_then(|status| {
                status.ok_or_else(|| std::io::Error::other("The child still runs"))
            })
        };
        match waited {
            Ok(_) => {
                self.child.take();
                Ok(())
            }
            Err(wait) => Err(CleanupFailure {
                pid,
                kill: killed.err(),
                wait,
            }),
        }
    }

    fn kill(&mut self) -> std::io::Result<()> {
        self.operation("kill")?;
        self.child.as_mut().map_or(Ok(()), |child| child.kill())
    }

    fn wait(&mut self) -> std::io::Result<std::process::ExitStatus> {
        let result = self.operation("wait").and_then(|()| match &mut self.child {
            Some(child) => child.wait(),
            None => Err(std::io::Error::other("The child is not owned")),
        });
        self.noting_lost_child(result)
    }

    /// Hold the menu bar's start lock, waiting up to 30 seconds for another start.
    fn starting(&mut self, ready: &Ready) -> Result<backstage_core::files::LockFile> {
        use fs2::FileExt;
        use std::os::unix::fs::OpenOptionsExt;

        let lock = fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .mode(0o600)
            .open(self.output.join(START_LOCK))?;

        let refused = start_refused();
        let mut last = None;
        for _ in 0..300 {
            self.check(ready, "waiting for lock")?;
            match lock.try_lock_exclusive() {
                Ok(()) => return Ok(backstage_core::files::LockFile(lock)),
                Err(error) => last = Some(error),
            }
            self.operation("lock contention")?;
            std::thread::sleep(Duration::from_millis(100));
        }

        Err(match last {
            Some(cause) => refused.with_source(cause),
            None => refused,
        })
    }

    /// A step tests can fail or hold; nothing in a shipping build.
    fn operation(&mut self, _point: &str) -> std::io::Result<()> {
        #[cfg(test)]
        if let Some(test) = &mut self.test {
            return (test.operation)(_point);
        }
        Ok(())
    }
}

struct CleanupFailure {
    pid: u32,
    kill: Option<std::io::Error>,
    wait: std::io::Error,
}

struct StartupFailure {
    primary: Error,
    cleanup: CleanupFailure,
}

impl std::fmt::Debug for StartupFailure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StartupFailure")
            .field("pid", &self.cleanup.pid)
            .field("kill_failed", &self.cleanup.kill.is_some())
            .field("wait_kind", &self.cleanup.wait.kind())
            .finish_non_exhaustive()
    }
}

impl std::fmt::Display for StartupFailure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Termination of menu bar process {} is unknown",
            self.cleanup.pid
        )
    }
}

impl std::error::Error for StartupFailure {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.primary)
    }
}

/// The lock one start of the menu bar holds at a time, and how long
/// another waits for it.
const START_LOCK: &str = "menubar.lock";
const START_WAIT: Duration = Duration::from_secs(30);

fn start_refused() -> Error {
    Error::new(Code::Busy, "Another menu bar start is still running")
}

fn startup_cancelled() -> Error {
    Error::new(Code::Menubar, "The menu bar start was cancelled")
}

/// The last JSON reply the serving process wrote to its log.
fn last_reply(log: &Path) -> Option<serde_json::Value> {
    let said = fs::read_to_string(log).ok()?;
    let start = said
        .rfind("\n{")
        .map(|at| at + 1)
        .or_else(|| said.find('{'))?;

    serde_json::from_str(said[start..].trim()).ok()
}

/// A menu bar that was stopped, and the port it was told to serve, when it
/// was told one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stopped {
    pub port: Option<u16>,
}

/// Stop every running menu bar (as `uninstall` and `update` must), so it
/// can be started again as it was. The one its record names is signalled
/// only while the very process that wrote it runs. Any other process of
/// this account that runs `backstage menubar` to serve it is a menu bar too,
/// one whose record was lost, replaced or can't be read. None only when no menu bar runs.
///
/// # Errors
///
/// Returns a menu bar error when this account's processes or a command line
/// can't be read, one can't be signalled, one has not been seen to exit by the
/// deadline, or the record can't be read while a menu bar still holds its
/// place. It may still run then, and its record stays.
pub fn stop(output: &Path) -> Result<Option<Stopped>> {
    // A start under way finishes first, so the menu bar it starts is found,
    // and no other starts while they are found and stopped.
    let starting = backstage_core::files::open_lock(&output.join(START_LOCK))?;
    backstage_core::files::lock_within(
        &starting,
        backstage_core::files::Lock::Exclusive,
        START_WAIT,
    )
    .map_err(|held| start_refused().with_source(held.0))?;

    let (recorded, unreadable) = match crate::viewer::menu_bar(output) {
        Presence::Alive(bar) if !bar.process.is_this_one() => (Some(bar.process), None),
        Presence::Alive(_) | Presence::Absent => (None, None),
        Presence::Unknown(error) => (None, Some(error)),
    };
    let exe = std::env::current_exe()?;
    let me = i32::try_from(std::process::id()).unwrap_or(-1);
    let mut found = menu_bars(
        listed(),
        me,
        exe.file_name().unwrap_or_default(),
        |process| match backstage_core::process::arguments(process.instance.pid) {
            Ok(arguments) => Ok(Some(arguments)),
            Err(_) if process.instance.ended() => Ok(None),
            Err(error) => Err(error),
        },
    )?;
    if let Some(process) = recorded
        && !found.iter().any(|(_, listed)| *listed == process)
    {
        found.push((Stopped { port: None }, process));
    }

    // Each finishes what changes the helper first (a Recover can take most
    // of a minute), and keeps its port until then.
    let deadline = std::time::Instant::now() + STOP_WAIT;
    let mut ran = None;
    for (bar, instance) in found {
        let stopped = stopped(
            bar,
            || instance.state(),
            || {
                nix::sys::signal::kill(
                    nix::unistd::Pid::from_raw(instance.pid),
                    nix::sys::signal::Signal::SIGINT,
                )
            },
            || {
                std::thread::sleep(Duration::from_millis(100));
                std::time::Instant::now() < deadline
            },
        )?;
        ran = ran.or(stopped);
    }
    match unreadable {
        Some(error) if alone(output)?.is_none() => Err(error),
        _ => Ok(ran),
    }
}

/// [`stop`] the menu bar whose records `output` holds. When where they are
/// can't be told (`output` says why), a menu bar is known not to run only
/// when no other process of this account runs Backstage.
///
/// # Errors
///
/// Returns what [`stop`] returns, or a menu bar error when `output` failed
/// and this account's processes can't be listed or another runs Backstage.
pub fn stop_located(output: Result<PathBuf>) -> Result<Option<Stopped>> {
    match output {
        Ok(output) => stop(&output),
        Err(unlocated) => {
            let exe = std::env::current_exe()?;
            let name = exe.file_name().unwrap_or_default();
            let me = i32::try_from(std::process::id()).unwrap_or(-1);
            elsewhere(unlocated, listed(), me, name)
        }
    }
}

#[cfg(test)]
thread_local! {
    /// The processes [`listed`] gives on this thread, when a test says.
    pub(crate) static LISTED: std::cell::RefCell<Option<Vec<backstage_core::process::Info>>> =
        const { std::cell::RefCell::new(None) };
}

/// This account's processes.
fn listed() -> Result<Vec<backstage_core::process::Info>> {
    #[cfg(test)]
    if let Some(listed) = LISTED.with(|listed| listed.borrow().clone()) {
        return Ok(listed);
    }
    backstage_core::process::of_user(nix::unistd::getuid().as_raw())
}

/// With the menu bar's records not found (`unlocated` says why), whether
/// one may run: any of `processes` named `name`, as the kernel keeps it,
/// other than `me` and its ancestors and processes that have exited.
fn elsewhere(
    unlocated: Error,
    processes: Result<Vec<backstage_core::process::Info>>,
    me: i32,
    name: &std::ffi::OsStr,
) -> Result<Option<Stopped>> {
    let processes = processes.map_err(|error| undecided().with_source(error))?;

    let mut mine = vec![me];
    let mut at = me;
    while let Some(parent) = processes
        .iter()
        .find(|process| process.instance.pid == at)
        .map(|process| process.ppid)
        .filter(|parent| *parent > 1 && !mine.contains(parent))
    {
        mine.push(parent);
        at = parent;
    }

    match processes.iter().find(|process| {
        !process.zombie && !mine.contains(&process.instance.pid) && named(process, name)
    }) {
        None => Ok(None),
        Some(process) => Err(Error::new(
            Code::Menubar,
            format!(
                "Backstage can't find the menu bar's record while Backstage runs as process {}",
                process.instance.pid
            ),
        )
        .with_source(unlocated)),
    }
}

/// Whether `process` runs a command named `name`, as the kernel keeps it:
/// at most its first 16 bytes.
fn named(process: &backstage_core::process::Info, name: &std::ffi::OsStr) -> bool {
    use std::os::unix::ffi::OsStrExt;
    let name = name.as_bytes();
    process.name.as_bytes() == name.get(..16).unwrap_or(name)
}

/// The menu bars among `processes`, and how each was started: live ones
/// other than `me`, named `name`, whose command line as `arguments` reads
/// it (None once gone) runs `backstage menubar` to serve it. An ancestor of
/// `me` counts: the menu bar's app starts updates of its own.
fn menu_bars(
    processes: Result<Vec<backstage_core::process::Info>>,
    me: i32,
    name: &std::ffi::OsStr,
    mut arguments: impl FnMut(&backstage_core::process::Info) -> Result<Option<Vec<String>>>,
) -> Result<Vec<(Stopped, backstage_core::process::Instance)>> {
    let processes = processes.map_err(|error| undecided().with_source(error))?;
    let mut found = Vec::new();
    for process in processes
        .iter()
        .filter(|process| !process.zombie && process.instance.pid != me && named(process, name))
    {
        let arguments = arguments(process).map_err(|error| undecided().with_source(error))?;
        if let Some(bar) = arguments.and_then(|arguments| started_as(&arguments, process.ppid)) {
            found.push((bar, process.instance));
        }
    }
    Ok(found)
}

/// How the `backstage menubar` whose arguments are `arguments` and whose
/// parent is `parent` was started, when it serves: one asked to `--serve`, or started at
/// login, as launchd's child. None for any other command, and for one that
/// renders or changes its login item.
fn started_as(arguments: &[String], parent: i32) -> Option<Stopped> {
    let mut rest = arguments.iter().skip(1).map(String::as_str);
    let (mut menubar, mut serve, mut port) = (false, false, None);
    while let Some(argument) = rest.next() {
        let (flag, value) = argument
            .split_once('=')
            .map_or((argument, None), |(flag, value)| (flag, Some(value)));
        match flag {
            "menubar" if !menubar && value.is_none() => menubar = true,
            "--serve" => serve = true,
            "--port" => port = Some(value.or_else(|| rest.next())?.parse().ok()?),
            "--config" | "--wait" if value.is_none() => {
                rest.next();
            }
            "--config" | "--wait" | "--json" | "--allow-disrupt" => {}
            // Nothing may follow it: the menu bar takes no arguments.
            "--" if value.is_none() && rest.next().is_none() => {}
            _ => return None,
        }
    }
    (menubar && (serve || parent == 1)).then_some(Stopped { port })
}

fn undecided() -> Error {
    Error::new(
        Code::Menubar,
        "Backstage could not tell whether the menu bar runs",
    )
}

/// Ask the menu bar `bar` to stop with `signal`, then `look` at its process
/// until it is gone, while `wait` allows: only a process seen gone has
/// stopped. One already gone is not signalled, and was not running to be
/// stopped; a suspended one can't quit, so it is refused at once.
fn stopped(
    bar: Stopped,
    mut look: impl FnMut() -> backstage_core::process::State,
    signal: impl FnOnce() -> nix::Result<()>,
    mut wait: impl FnMut() -> bool,
) -> Result<Option<Stopped>> {
    use backstage_core::process::State;
    match look() {
        State::Gone => return Ok(None),
        State::Stopped => {
            return Err(Error::new(
                Code::Menubar,
                "The menu bar is suspended, so it can't quit",
            ));
        }
        State::Running | State::Unknown => {}
    }
    match signal() {
        Ok(()) | Err(nix::errno::Errno::ESRCH) => {}
        Err(errno) => {
            return Err(
                Error::new(Code::Menubar, "Backstage could not stop the menu bar")
                    .with_source(errno),
            );
        }
    }
    loop {
        if look() == State::Gone {
            return Ok(Some(bar));
        }
        if !wait() {
            return Err(Error::new(
                Code::Menubar,
                "The menu bar did not stop within a minute",
            ));
        }
    }
}

/// How long [`stop`] waits for the menu bar to exit: 60 seconds, beyond a
/// Recover's worst case of about 50, which it lets finish.
const STOP_WAIT: Duration = Duration::from_secs(60);

/// What to do with "Open at Login".
#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum Login {
    On,
    Off,
    Status,
}

impl Login {
    /// The state as the command line and the app name it.
    pub(crate) fn parse(state: &str) -> Result<Self> {
        match state {
            "on" => Ok(Self::On),
            "off" => Ok(Self::Off),
            "status" => Ok(Self::Status),
            _ => Err(Error::new(
                Code::Usage,
                "Open at Login takes on, off or status",
            )),
        }
    }

    fn as_str(self) -> &'static str {
        match self {
            Self::On => "on",
            Self::Off => "off",
            Self::Status => "status",
        }
    }
}

/// Turn "Open at Login" `on` or `off`, or report its `status`, as the
/// command line names them.
///
/// # Errors
///
/// Rejects an unsupported login state or returns failures inspecting or changing Backstage's
/// login item.
pub fn login(state: &str) -> Result<serde_json::Value> {
    set_login(Login::parse(state)?)
}

/// Apply `login`; only the app (as part of Backstage.app) can register its
/// login agent.
///
/// # Errors
///
/// Returns failures inspecting or changing Backstage's login item.
pub fn set_login(login: Login) -> Result<serde_json::Value> {
    let output = backstage_core::spawn::spawn(
        std::process::Command::new(app_program()?)
            .args(["--login", login.as_str()])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped()),
    )
    .and_then(std::process::Child::wait_with_output)?;
    let reply: serde_json::Value = serde_json::from_slice(&output.stdout)
        .map_err(|_| Error::new(Code::Menubar, "The menu bar did not report its login item"))?;

    // Turning it on or off is the person's choice, and init keeps it.
    if login != Login::Status && reply["ok"] == true {
        decide_login();
    }

    Ok(reply)
}

/// Where the decision about opening at login is remembered.
fn login_record() -> Option<PathBuf> {
    backstage_core::config::home()
        .ok()
        .map(|home| home.join("Library/Application Support/Backstage/menubar-login"))
}

/// Whether opening the menu bar at login was decided (by init or the person).
pub fn login_decided() -> bool {
    login_record().is_some_and(|path| path.exists())
}

/// Remember that opening at login was decided.
pub fn decide_login() {
    if let Some(path) = login_record() {
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let _ = fs::write(path, b"decided\n");
    }
}

/// Forget that opening at login was decided, so setting Backstage up again
/// decides it afresh.
pub(crate) fn forget_login() {
    if let Some(path) = login_record() {
        let _ = fs::remove_file(path);
    }
}

/// The app to run, and the configuration its commands must use.
pub struct Program {
    pub(crate) executable: PathBuf,
    pub(crate) config: PathBuf,
}

impl Program {
    /// The app for the configuration at `config`.
    ///
    /// # Errors
    ///
    /// Returns configuration, installed-app or executable-location failures while selecting a
    /// viewer program.
    pub fn new(config: &Path) -> Result<Self> {
        Ok(Self {
            executable: app_program()?,
            config: fs::canonicalize(config)?,
        })
    }
}

/// The app's executable: the signed one shipped in Backstage.app, or in a
/// development checkout the package built here.
///
/// # Errors
///
/// Returns an error when the supported Backstage app executable cannot be located or validated.
pub fn app_program() -> Result<PathBuf> {
    shipped_app()?.map_or_else(development, Ok)
}

/// The package in the checkout this binary was built from, built with SwiftPM.
fn development() -> Result<PathBuf> {
    let package = checkout().join("app");
    if !package.join("Package.swift").is_file() {
        return Err(Error::new(
            Code::Menubar,
            format!("Run the menu bar from Backstage.app; install it with: {INSTALL_COMMAND}"),
        ));
    }

    let swift = |args: &[&str]| {
        backstage_core::spawn::output(
            std::process::Command::new("/usr/bin/swift")
                .args(args)
                .arg("--package-path")
                .arg(&package),
        )
            .map_err(|_| {
                Error::new(
                    Code::Menubar,
                    "Building the menu bar needs the Xcode Command Line Tools; run xcode-select --install",
                )
            })
    };

    let built = swift(&["build", "-c", "release", "--product", APP_EXECUTABLE])?;
    if !built.status.success() {
        return Err(Error::new(
            Code::Menubar,
            format!(
                "The menu bar did not build: {}",
                first_line(&built.stderr, 300).unwrap_or_else(|| "no output".to_owned())
            ),
        ));
    }

    let bin = swift(&["build", "-c", "release", "--show-bin-path"])?;
    let directory = String::from_utf8_lossy(&bin.stdout).trim().to_owned();

    Ok(Path::new(&directory).join(APP_EXECUTABLE))
}

/// Start the app with `args` and hand it the URL on stdin. Its commands
/// run this very `backstage` with this configuration. Closing stdin asks the
/// app to quit by itself; dropping the returned child kills it outright
/// (`kill_on_drop`). The login job's name stays here: a `backstage` the app
/// runs is never the login agent ([`started_at_login`]).
async fn spawn(
    program: &Program,
    url: &str,
    secret: Option<&str>,
    args: &[&str],
) -> Result<(Child, ChildStdin)> {
    let cli = std::env::current_exe().and_then(fs::canonicalize)?;
    let mut child = backstage_core::spawn::spawn_async(
        Command::new(&program.executable)
            .args(args)
            .env_remove("XPC_SERVICE_NAME")
            .env("BACKSTAGE_CLI", cli)
            .env("BACKSTAGE_CONFIG", &program.config)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .kill_on_drop(true),
    )?;

    let mut stdin = child
        .stdin
        .take()
        .ok_or_else(|| Error::new(Code::Menubar, "The menu bar has no input"))?;
    // The URL, then the secret the app names itself by: given only here,
    // never on disk or in its arguments or environment.
    let mut first = format!("{url}\n");
    if let Some(secret) = secret {
        first.push_str(&format!("secret {secret}\n"));
    }
    stdin.write_all(first.as_bytes()).await?;
    stdin.flush().await?;

    Ok((child, stdin))
}

/// A line the service sends the app on its stdin.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Line {
    /// Bring the viewer window forward.
    Viewer,
}

impl Line {
    fn text(self) -> &'static str {
        match self {
            Self::Viewer => "viewer\n",
        }
    }
}

/// The running app. Dropping it stops the app.
pub(crate) struct App {
    child: Child,
    writer: tokio::task::JoinHandle<()>,
}

impl App {
    /// Start the app, giving it `secret` to name itself by; each of
    /// `lines` is passed on to it.
    pub(crate) async fn launch(
        program: &Program,
        url: &str,
        secret: &str,
        mut lines: tokio::sync::mpsc::UnboundedReceiver<Line>,
    ) -> Result<Self> {
        let (child, mut stdin) = spawn(program, url, Some(secret), &[]).await?;
        let writer = tokio::spawn(async move {
            while let Some(line) = lines.recv().await {
                if stdin.write_all(line.text().as_bytes()).await.is_err()
                    || stdin.flush().await.is_err()
                {
                    // The app is gone: later lines are refused, not kept.
                    return;
                }
            }

            // Its stdin stays open until the app is dropped.
            std::future::pending::<()>().await;
        });

        Ok(Self { child, writer })
    }

    /// The app's process, as macOS names it, while it runs.
    pub(crate) fn process(&self) -> Option<backstage_core::process::Instance> {
        let pid = i32::try_from(self.child.id()?).ok()?;
        let start = backstage_core::process::start(pid).ok()?;
        Some(backstage_core::process::Instance::new(pid, start))
    }

    /// Resolves when the person quits the app.
    pub(crate) async fn exited(&mut self) {
        let _ = self.child.wait().await;
    }
}

impl Drop for App {
    fn drop(&mut self) {
        // The aborted writer closes stdin once the runtime drops it, but
        // the app does not wait for that: its child handle drops right
        // after this, and `kill_on_drop` kills it then.
        self.writer.abort();
    }
}

/// The arguments that render the panel to `path` in one appearance.
fn render_args(path: &str, dark: bool) -> Vec<&str> {
    let mut args = vec!["--render", path];

    if dark {
        args.push("--dark");
    }

    args
}

/// Draw the app's panel, fed by the viewer at `url`, to a PNG.
pub(crate) async fn render(program: &Program, url: &str, path: &Path, dark: bool) -> Result<()> {
    let target = path
        .to_str()
        .ok_or_else(|| Error::new(Code::Usage, "The render path must be UTF-8"))?;
    let (mut child, _stdin) = spawn(program, url, None, &render_args(target, dark)).await?;
    let status = tokio::time::timeout(Duration::from_secs(30), child.wait())
        .await
        .map_err(|_| Error::new(Code::Menubar, "The menu bar did not finish rendering"))??;
    if !status.success() {
        return Err(Error::new(
            Code::Menubar,
            format!("The menu bar could not render ({status})"),
        ));
    }

    Ok(())
}

#[cfg(test)]
#[path = "menubar_tests.rs"]
mod tests;
