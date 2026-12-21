use super::{
    Actor, Client,
    tests::{answer, dispatched, native_client, run_of, standalone_input},
};
use crate::test_support::client_in;
use backstage_control::Controller;
use backstage_core::{error::Code, process, test_support::rerun};
use nix::{
    sys::signal::{Signal, kill},
    unistd::Pid,
};
use serde_json::{Value, json};
use std::{
    path::{Path, PathBuf},
    process::{Child, Stdio},
    time::{Duration, Instant},
};

const FOLDER: &str = "BACKSTAGE_TEST_FAULT_FOLDER";
const STEP: &str = "BACKSTAGE_TEST_FAULT_STEP";
const AGENT: &str = "client::faults::an_agent_in_its_own_process";
const SERVICE: &str = "client::faults::a_helper_service_in_its_own_process";
const LIMIT: Duration = Duration::from_secs(40);

const COMMAND: &str = "echo $$ > pid.new; mv pid.new pid; until [ -e finish ]; do [ -d \"$PWD\" ] || exit; sleep 0.02; done; touch finished";

fn client_at(folder: &Path, state: &Path) -> Client {
    let uid = nix::unistd::getuid().as_raw();
    let mut client = client_in(folder);
    client.config.helper_uid = uid;
    client.transport = client.input_transport();
    client.transport.path = folder.join("daemon.sock");
    client.controller = client.asking(Controller::at(uid, state));
    client
}

#[tokio::test]
async fn a_helper_service_in_its_own_process() {
    if let Some(folder) = std::env::var_os(FOLDER) {
        backstage_daemon::test_support::serve_kept_in(Path::new(&folder), LIMIT).await;
    }
}

#[tokio::test]
async fn an_agent_in_its_own_process() {
    let (Some(folder), Ok(step)) = (std::env::var_os(FOLDER), std::env::var(STEP)) else {
        return;
    };
    let folder = PathBuf::from(folder);
    let client = client_at(&folder, &folder.join("state"));
    let reached = || std::fs::write(folder.join("reached"), b"").unwrap();
    match step.as_str() {
        "waiting" => {
            let waiting = client.controller.clone().waiting(LIMIT);
            let _ = waiting.acquire(false);
        }
        "holding" => {
            let _ownership = client.controller.acquire(false).unwrap();
            reached();
            std::thread::sleep(LIMIT);
        }
        "noted" => {
            let _ownership = client.controller.acquire(false).unwrap();
            let _claim = client.controller.quarantine().unwrap();
            reached();
            std::thread::sleep(LIMIT);
        }
        _ => {
            let said = match command(&client, &folder).await {
                Ok(reply) => json!({"ok": reply["ok"], "uncertain": reply["uncertain"] == true}),
                Err(error) => json!({"ok": false, "uncertain": error.uncertain}),
            };
            std::fs::write(folder.join("said.new"), said.to_string()).unwrap();
            std::fs::rename(folder.join("said.new"), folder.join("said")).unwrap();
        }
    }
}

async fn command(client: &Client, folder: &Path) -> backstage_core::error::Result<Value> {
    let script = format!("cd '{}' && {COMMAND}", folder.display());
    let ownership = client.controller.acquire_beside_commands()?;
    let run = run_of(&["/bin/sh", "-c", &script], 60_000);
    client.mutate(run, None, None, Some(ownership)).await
}

struct Process(Child);

impl Process {
    fn start(test: &str, folder: &Path, step: &str) -> Self {
        Self(
            backstage_core::spawn::spawn(
                rerun(test)
                    .env(FOLDER, folder)
                    .env(STEP, step)
                    .stdout(Stdio::null()),
            )
            .unwrap(),
        )
    }

    fn signal(&self, signal: Signal) {
        kill(Pid::from_raw(i32::try_from(self.0.id()).unwrap()), signal).unwrap();
    }

    fn kill(&mut self) {
        self.0.kill().unwrap();
        self.0.wait().unwrap();
    }
}

impl Drop for Process {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

struct Desk {
    folder: tempfile::TempDir,
    next: Client,
    service: Process,
}

struct SmallDisk {
    folder: tempfile::TempDir,
}

impl SmallDisk {
    fn at(mount: &Path) -> Self {
        let folder = tempfile::tempdir().unwrap();
        let image = folder.path().join("small.dmg");
        std::fs::create_dir_all(mount).unwrap();
        hdiutil(&["create", "-quiet", "-size", "2m", "-fs", "HFS+"], &image);
        let mounted = mount.to_str().unwrap();
        hdiutil(
            &["attach", "-quiet", "-nobrowse", "-mountpoint", mounted],
            &image,
        );
        std::os::unix::fs::symlink(mount, folder.path().join("mount")).unwrap();
        Self { folder }
    }

    fn filler(&self) -> PathBuf {
        self.folder.path().join("mount/filler")
    }

    fn fill(&self) {
        use std::io::Write;
        let mut filler = std::fs::File::create(self.filler()).unwrap();
        for size in [64 * 1024, 4096, 1] {
            while filler.write_all(&vec![1; size]).is_ok() {}
        }
    }

    fn free(&self) {
        std::fs::remove_file(self.filler()).unwrap();
    }
}

impl Drop for SmallDisk {
    fn drop(&mut self) {
        hdiutil(
            &["detach", "-quiet", "-force"],
            &self.folder.path().join("mount"),
        );
    }
}

fn hdiutil(arguments: &[&str], last: &Path) {
    let output = backstage_core::spawn::output(
        std::process::Command::new("/usr/bin/hdiutil")
            .args(arguments)
            .arg(last),
    )
    .unwrap();
    assert!(output.status.success(), "{arguments:?}: {output:?}");
}

impl Desk {
    fn new() -> Self {
        Self::at(tempfile::Builder::new().tempdir_in("/tmp").unwrap())
    }

    fn at(folder: tempfile::TempDir) -> Self {
        let next = client_at(folder.path(), &folder.path().join("state"));
        let service = Self::service(folder.path());
        Self {
            folder,
            next,
            service,
        }
    }

    fn service(folder: &Path) -> Process {
        let service = Process::start(SERVICE, folder, "");
        let socket = folder.join("daemon.sock");
        until("the helper service answers", || {
            std::os::unix::net::UnixStream::connect(&socket).is_ok()
        });
        service
    }

    fn restart_service(&mut self) {
        self.service.kill();
        self.service = Self::service(self.folder.path());
    }

    fn agent(&self, step: &str) -> Process {
        Process::start(AGENT, self.folder.path(), step)
    }

    fn has(&self, name: &str) -> bool {
        self.folder.path().join(name).exists()
    }

    fn reached(&self, name: &str) {
        until(name, || self.has(name));
    }

    fn finish(&self) {
        std::fs::write(self.folder.path().join("finish"), b"").unwrap();
    }

    fn said(&self) -> Value {
        self.reached("said");
        serde_json::from_slice(&std::fs::read(self.folder.path().join("said")).unwrap()).unwrap()
    }

    fn running(&self) -> process::Instance {
        self.reached("pid");
        let pid = std::fs::read_to_string(self.folder.path().join("pid")).unwrap();
        let pid = pid.trim().parse().unwrap();
        process::info(pid).unwrap().unwrap().instance
    }

    fn remembered(&self) {
        let changes = self.folder.path().join("changes");
        until("the service remembers the command", || {
            std::fs::read_dir(&changes)
                .unwrap()
                .flatten()
                .map(|entry| entry.path())
                .filter(|path| path.extension().is_some_and(|ending| ending == "json"))
                .filter_map(|path| std::fs::read_to_string(path).ok())
                .any(|kept| kept.contains("\"done\""))
        });
    }

    fn again(&self) {
        for left in ["pid", "said", "finish", "finished"] {
            let _ = std::fs::remove_file(self.folder.path().join(left));
        }
    }

    fn goes_on(&self, after: &str) {
        let taken = self.next.controller.acquire(false);
        assert!(taken.is_ok(), "{after}: {:?}", taken.err());
        assert!(
            self.next.controller.pending().unwrap().is_empty(),
            "{after}"
        );
    }

    fn unknown_until_recovery(&self, after: &str) {
        let refused = self.next.controller.acquire(false).unwrap_err();
        assert_eq!(refused.code, "uncertain", "{after}");
        let recovering = self.next.controller.acquire(true).unwrap();
        self.next.controller.clear().unwrap();
        drop(recovering);
        self.goes_on(after);
    }
}

fn until(what: &str, mut holds: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(15);
    while !holds() {
        assert!(Instant::now() < deadline, "never: {what}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn an_agent_killed_before_it_acts_leaves_control_free() {
    let desk = Desk::new();
    let held = desk.next.controller.acquire(false).unwrap();
    let mut waiting = desk.agent("waiting");
    let in_line = || {
        std::fs::read_dir(desk.folder.path().join("state"))
            .unwrap()
            .flatten()
            .filter(|entry| entry.path().extension().is_some_and(|it| it == "waiting"))
            .any(|line| std::fs::read_dir(line.path()).unwrap().next().is_some())
    };
    until("the agent waits in line", in_line);
    waiting.kill();
    drop(held);
    desk.goes_on("killed in line");

    let mut holding = desk.agent("holding");
    desk.reached("reached");
    assert_eq!(
        desk.next.controller.acquire(false).unwrap_err().code,
        "busy"
    );
    holding.kill();
    desk.goes_on("killed in control");
}

#[test]
fn an_agent_killed_between_noting_and_sending_needs_recovery() {
    let desk = Desk::new();
    let mut agent = desk.agent("noted");
    desk.reached("reached");
    agent.kill();
    desk.unknown_until_recovery("killed before it sent");
}

#[test]
fn an_agent_killed_after_sending_is_settled_by_what_the_service_knows() {
    let desk = Desk::new();
    let mut agent = desk.agent("command");
    let command = desk.running();
    agent.kill();
    desk.goes_on("killed while its command ran");
    until("its command ended", || command.ended());
    assert!(!desk.has("finished"));

    let desk = Desk::new();
    let mut agent = desk.agent("command");
    desk.running();
    agent.signal(Signal::SIGSTOP);
    desk.finish();
    desk.remembered();
    agent.kill();
    desk.goes_on("killed before it read the reply");
    assert!(desk.has("finished"));
}

#[test]
fn a_killed_service_leaves_a_known_state_at_every_step() {
    let mut desk = Desk::new();
    desk.service.kill();
    let _agent = desk.agent("command");
    assert_eq!(desk.said(), json!({"ok": false, "uncertain": false}));
    assert!(!desk.has("pid"));
    desk.goes_on("killed before the command was sent");

    let mut desk = Desk::new();
    let _agent = desk.agent("command");
    let command = desk.running();
    desk.service.kill();
    assert_eq!(desk.said(), json!({"ok": false, "uncertain": true}));
    desk.restart_service();
    until("its command ended", || command.ended());
    desk.unknown_until_recovery("killed while a command ran");

    let mut desk = Desk::new();
    let mut agent = desk.agent("command");
    desk.running();
    agent.signal(Signal::SIGSTOP);
    desk.finish();
    desk.remembered();
    desk.restart_service();
    agent.kill();
    desk.goes_on("killed after the command finished, with its agent");
}

#[test]
fn what_a_command_started_ends_after_both_the_service_and_the_command_died() {
    let mut desk = Desk::new();
    let folder = desk.folder.path().to_owned();
    let script = format!(
        "cd '{}'; sh -c 'echo $$ > pid.new; mv pid.new pid; exec sleep 60' >/dev/null 2>&1 & while echo x; do sleep 0.05; done",
        folder.display()
    );
    let client = desk.next.clone();
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let running = runtime.spawn(async move {
        let ownership = client.controller.acquire_beside_commands().unwrap();
        let run = run_of(&["/bin/sh", "-c", &script], 60_000);
        client.mutate(run, None, None, Some(ownership)).await
    });
    let left = desk.running();
    std::thread::sleep(Duration::from_secs(2));
    desk.service.kill();
    assert!(runtime.block_on(running).unwrap().unwrap_err().uncertain);
    std::thread::sleep(Duration::from_millis(500));
    desk.restart_service();
    until("what it started ended", || left.ended());
}

#[test]
fn a_full_disk_refuses_a_command_before_it_starts() {
    for full in ["state", "commands"] {
        let folder = tempfile::Builder::new().tempdir_in("/tmp").unwrap();
        let disk = SmallDisk::at(&folder.path().join(full));
        let desk = Desk::at(folder);
        disk.fill();
        let _agent = desk.agent("command");
        assert_eq!(
            desk.said(),
            json!({"ok": false, "uncertain": false}),
            "{full}"
        );
        assert!(!desk.has("pid"), "{full}");
        disk.free();
        desk.goes_on(full);
        desk.again();
        desk.finish();
        let _agent = desk.agent("command");
        assert_eq!(
            desk.said(),
            json!({"ok": true, "uncertain": false}),
            "{full}"
        );
        drop(desk);
    }
}

#[test]
fn a_disk_that_fills_under_a_command_keeps_its_outcome_and_the_persons_stop() {
    let folder = tempfile::Builder::new().tempdir_in("/tmp").unwrap();
    let disk = SmallDisk::at(&folder.path().join("state"));
    let desk = Desk::at(folder);
    let _agent = desk.agent("command");
    desk.running();
    disk.fill();
    desk.finish();
    assert_eq!(desk.said(), json!({"ok": true, "uncertain": false}));
    disk.free();
    desk.goes_on("filled while a command ran");

    desk.again();
    let _agent = desk.agent("command");
    let command = desk.running();
    disk.fill();
    let mut person = desk.next.clone();
    person.actor = Actor::Viewer;
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let refused = runtime.block_on(person.hold(true)).unwrap_err();
    assert_eq!(refused.code, "io", "it could not be saved");
    until("its command ended", || command.ended());
    disk.free();
}

#[tokio::test]
async fn a_killed_input_service_leaves_a_known_state_at_every_step() {
    for dies_at in ["acquire", "input", "release"] {
        let (_folder, client, listener, session) = native_client();
        let mut caller = Box::pin(standalone_input(&client, &session));
        for (step, reply) in [
            ("acquire", json!({"ok": true})),
            ("input", json!({"ok": true, "performed": 2})),
            ("release", json!({"ok": true})),
        ] {
            let mut peer = dispatched(&mut caller, &listener, step).await;
            if step == dies_at {
                break;
            }
            answer(&mut peer, reply).await;
        }
        drop(listener);
        let said = caller.await;
        assert!(said.is_err() || said.unwrap()["uncertain"] == true);
        let next = client.controller.acquire(false).map(drop);
        assert_eq!(next.unwrap_err().code, Code::Uncertain, "{dies_at}");
        super::tests::recovery_settles_the_abandoned_claim(&client);
    }
}
