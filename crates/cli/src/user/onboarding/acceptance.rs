//! Allow records consent; the requesting Backstage owns and drives setup.
use super::problem;
use backstage_client::setup::executor;
use backstage_control::{Controller, ExecutorClaims};
use backstage_core::{
    account,
    app_bundle::signed_executable,
    error::{Code, Result},
};
use backstage_native::native::endpoint;
use serde_json::{Value, json};
use std::{
    cell::RefCell,
    io::{ErrorKind, Read, Write},
    os::unix::process::CommandExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, Instant},
};

pub(super) fn listening(uid: u32) -> bool {
    std::os::unix::net::UnixStream::connect(socket(uid)).is_ok()
}

fn socket(uid: u32) -> PathBuf {
    backstage_daemon::user::setup::pairing::acceptance(uid).with_file_name("setup.sock")
}

fn verify(pairing: &backstage_daemon::user::setup::pairing::Pairing) -> Result<()> {
    if backstage_daemon::user::setup::pairing::request().as_ref() != Some(pairing) {
        return Err(problem(
            "The helper request changed; choose the helper again",
        ));
    }
    let helper = account::account_with_uid(pairing.helper_uid)?
        .ok_or_else(|| problem("The chosen helper no longer exists"))?;
    if backstage_daemon::user::setup::identity::current(&helper).as_ref()
        != Some(&pairing.helper_identity)
        || backstage_core::user::account::administrator(&helper.name) != Some(false)
    {
        return Err(problem("The chosen helper account changed before setup"));
    }
    Ok(())
}

/// Check the Allow entry point against fresh account/request observations.
/// The startup seam runs the same unprivileged process protocol in tests.
pub(super) fn allow(
    shown: (u32, &str),
    here: (u32, &str),
    configured: bool,
    administrator: Option<bool>,
    pairing: Option<backstage_daemon::user::setup::pairing::Pairing>,
    start: impl FnOnce(&backstage_daemon::user::setup::pairing::Pairing) -> Result<Value>,
) -> Result<Value> {
    if configured {
        return Err(problem(
            "This account has Backstage settings of its own, so it cannot be a helper",
        ));
    }
    let pairing = pairing
        .filter(|p| p.helper_uid == here.0 && p.helper_name == here.1)
        .ok_or_else(|| problem("No account has chosen this one as its helper"))?;
    if pairing.controller_uid != shown.0 || pairing.controller_name != shown.1 {
        return Err(problem(
            "The account asking changed since this window showed it; open Backstage again",
        ));
    }
    if administrator != Some(false) {
        return Err(problem(
            "This account administers the Mac; a helper must be a standard account",
        ));
    }
    start(&pairing)
}

/// Only start a helper-owned listener. No authorization, layout preparation,
/// job changes or rollback runs on the Allow side of the handoff.
pub(super) fn signal(pairing: &backstage_daemon::user::setup::pairing::Pairing) -> Result<Value> {
    if backstage_daemon::user::setup::pairing::accepted(pairing) && listening(pairing.helper_uid) {
        return Ok(json!({"ok":true,"accepted":true}));
    }
    let mut command = Command::new(signed_executable()?);
    command.args(["onboarding", "accept-worker", "--ticket", &pairing.ticket]);
    signal_using(&mut command)
}

fn signal_using(command: &mut Command) -> Result<Value> {
    let mut child = backstage_core::spawn::spawn(
        command
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .process_group(0),
    )?;
    let output = child
        .stdout
        .take()
        .ok_or_else(|| problem("No setup pipe"))?;
    let mut receiver = executor::forward(output);
    let deadline = Instant::now() + Duration::from_secs(10);
    let mut bytes = Vec::new();
    let ready = loop {
        match receiver.next(deadline.saturating_duration_since(Instant::now())) {
            executor::Said::Bytes(chunk) => bytes.extend(chunk),
            executor::Said::Nothing if Instant::now() < deadline => continue,
            executor::Said::Nothing | executor::Said::Ended | executor::Said::Failed(_) => {
                break false;
            }
        }
        if bytes.contains(&b'\n') || bytes.len() > 64 {
            break bytes == b"ready\n";
        }
    };
    if !ready {
        let _ = child.kill();
        let _ = child.wait();
        return Err(problem(
            "Allow could not be confirmed. Open Backstage here to retry; any recorded acceptance is kept.",
        )
        .uncertain());
    }
    Ok(json!({"ok":true,"accepted":true}))
}

/// A helper-owned, nonprivileged setup worker. Its only persistent pre-handoff
/// change is a repeatable consent record; it never opens the person's files.
///
/// # Errors
///
/// Rejects an invalid, expired or mismatched ticket and returns account, consent or worker
/// failures. Unknown privileged work retains its recovery claim.
pub async fn accept_worker(ticket: &str) -> Result<Value> {
    signed_executable()?;
    let pairing = backstage_daemon::user::setup::pairing::request()
        .filter(|p| p.ticket == ticket)
        .ok_or_else(|| problem("The helper request changed before Allow"))?;
    let uid = nix::unistd::getuid().as_raw();
    if uid != pairing.helper_uid || nix::unistd::geteuid().as_raw() != uid {
        return Err(problem("Allow must run as the chosen helper"));
    }
    verify(&pairing)?;
    let path = socket(uid);
    let (listener, _endpoint) = endpoint::bind(
        &path,
        uid,
        "setup acceptance",
        endpoint::Directory::Shared(0o755),
    )
    .await?;
    verify(&pairing)?;
    backstage_core::files::write_atomic(
        &backstage_daemon::user::setup::pairing::acceptance(uid),
        &serde_json::to_vec(&pairing)?,
        0o644,
    )?;
    println!("ready");
    std::io::stdout().flush()?;
    // Idle listeners retire when the request changes, so a later choice can
    // reuse the endpoint without waiting for an earlier Allow to time out.
    let deadline = Instant::now() + Duration::from_secs(600);
    loop {
        if backstage_daemon::user::setup::pairing::read_request(Path::new(
            backstage_daemon::user::setup::pairing::REQUEST,
        ))
        .as_ref()
            != Some(&pairing)
        {
            return Err(problem("The helper request changed before setup"));
        }
        if Instant::now() >= deadline {
            return Err(problem("Open Backstage in the helper to resume acceptance"));
        }
        let Some(stream) =
            connection_of(&listener, pairing.controller_uid, Duration::from_secs(1)).await?
        else {
            continue;
        };
        let mut stream = stream.into_std()?;
        stream.set_nonblocking(false)?;
        stream.set_read_timeout(Some(Duration::from_secs(30)))?;
        stream.set_write_timeout(Some(Duration::from_secs(10)))?;
        let guard = backstage_daemon::user::setup::Guard {
            account: Some(pairing.helper_identity.clone()),
            logged_out: false,
        };
        // Synchronous work finishes before the worker exits, including after a
        // lost channel. The requester binds this PID before its first command.
        return serve_channel(
            &mut stream,
            &pairing.ticket,
            || verify(&pairing),
            |action| backstage_daemon::user::setup::run_guarded(action, &guard),
        )
        .map(|()| json!({"ok":true}));
    }
}

async fn connection_of(
    listener: &tokio::net::UnixListener,
    uid: u32,
    patience: Duration,
) -> Result<Option<tokio::net::UnixStream>> {
    let Ok(accepted) = tokio::time::timeout(patience, listener.accept()).await else {
        return Ok(None);
    };
    let (stream, _) = accepted?;
    Ok(stream
        .peer_cred()
        .is_ok_and(|peer| peer.uid() == uid)
        .then_some(stream))
}

fn receive(channel: &mut impl Read) -> Result<Value> {
    let mut bytes = Vec::new();
    for _ in 0..backstage_core::protocol::MAX_REQUEST {
        let mut byte = [0];
        channel.read_exact(&mut byte)?;
        if byte[0] == b'\n' {
            return Ok(serde_json::from_slice(&bytes)?);
        }
        bytes.push(byte[0]);
    }
    Err(problem("Setup reply is too large"))
}

fn send(channel: &mut impl Write, value: &Value) -> Result<()> {
    serde_json::to_writer(&mut *channel, value)?;
    channel.write_all(b"\n")?;
    channel.flush()?;
    Ok(())
}

/// Reuse the typed setup worker protocol, with a bounded, authenticated channel.
fn serve_channel(
    channel: &mut (impl Read + Write),
    ticket: &str,
    verify: impl Fn() -> Result<()>,
    run: impl Fn(backstage_daemon::user::setup::Request) -> Result<Value>,
) -> Result<()> {
    send(channel, &json!({"ok":true,"ticket":ticket}))?;
    loop {
        let value = receive(channel)?;
        if value["ticket"] != ticket {
            return Err(problem("The helper request changed"));
        }
        verify()?;
        if value["complete"] == true {
            send(channel, &json!({"ok":true}))?;
            return Ok(());
        }
        let action: backstage_daemon::user::setup::Request =
            serde_json::from_value(value["request"].clone())?;
        if !action.allowed_in_acceptance() {
            return Err(problem("First-login setup is not an acceptance operation"));
        }
        let outcome = run(action)
            .unwrap_or_else(|error| json!({"ok":false,"error":error.error,"uncertain":true}));
        send(channel, &outcome)?;
    }
}

enum Handoff {
    NoListener,
    Finished,
}

async fn listener(path: &Path) -> Result<Option<tokio::net::UnixStream>> {
    match tokio::net::UnixStream::connect(path).await {
        Ok(stream) => Ok(Some(stream)),
        Err(error)
            if matches!(
                error.kind(),
                ErrorKind::NotFound | ErrorKind::ConnectionRefused
            ) =>
        {
            Ok(None)
        }
        Err(error) => Err(error.into()),
    }
}

/// The person's status loop observes acceptance and finishes setup through the
/// worker. Only this account opens Controller::new and its durable claims.
async fn resume(
    config: &backstage_core::config::Config,
    pairing: backstage_daemon::user::setup::pairing::Pairing,
) -> Result<Handoff> {
    if !backstage_daemon::user::setup::pairing::accepted(&pairing) {
        return Err(problem("The recorded acceptance changed before setup"));
    }
    let Some(stream) = listener(&socket(pairing.helper_uid)).await? else {
        return Ok(Handoff::NoListener);
    };
    let credentials = stream.peer_cred()?;
    if credentials.uid() != pairing.helper_uid {
        return Err(problem("The setup worker is not the helper"));
    }
    let pid = credentials
        .pid()
        .filter(|pid| *pid > 1)
        .ok_or_else(|| problem("The setup worker process is unknown"))?;
    let stream = stream.into_std()?;
    stream.set_nonblocking(false)?;
    stream.set_read_timeout(Some(Duration::from_secs(60)))?;
    stream.set_write_timeout(Some(Duration::from_secs(10)))?;
    let controller = Controller::new(&config.desktop())?;
    let helper = account::account_with_uid(config.desktop().user().uid)?
        .ok_or_else(|| problem("The helper no longer exists"))?;
    let layout = backstage_daemon::user::setup::Layout::new(helper.uid, helper.home);
    let mut agent = super::expected_agent(&layout, pairing.controller_uid)?;
    agent.program = signed_executable()?;
    let client = backstage_client::client::Client::new(config.clone())?;
    let runtime = tokio::runtime::Handle::current();
    tokio::task::spawn_blocking(move || {
        drive(
            &controller,
            nix::unistd::Pid::from_raw(pid),
            stream,
            &pairing,
            |nothing_runs| {
                runtime.block_on(client.require_setup_idle(false, nothing_runs))?;
                verify(&pairing)
            },
            agent,
            &layout.paths().logs(),
        )
    })
    .await
    .map_err(|error| {
        problem("The setup connection ended")
            .uncertain()
            .with_source(error)
    })??;
    Ok(Handoff::Finished)
}

fn drive(
    controller: &Controller,
    worker: nix::unistd::Pid,
    mut channel: impl Read + Write,
    pairing: &backstage_daemon::user::setup::pairing::Pairing,
    verify: impl FnOnce(&mut dyn FnMut() -> bool) -> Result<()>,
    agent: backstage_daemon::user::setup::Agent,
    logs: &Path,
) -> Result<()> {
    let ticket = pairing.ticket.as_str();
    let _ownership = controller.acquire(true)?;
    let hello = receive(&mut channel)?;
    if hello["ok"] != true || hello["ticket"] != ticket {
        return Err(problem("The acceptance is for an earlier request"));
    }
    let channel = RefCell::new(channel);
    let run = |action: &backstage_daemon::user::setup::Request| -> Result<Value> {
        let mut stream = channel.borrow_mut();
        send(&mut *stream, &json!({"ticket":ticket,"request":action}))?;
        backstage_daemon::user::setup::acknowledged(receive(&mut *stream)?).map_err(|unfinished| {
            problem(unfinished.reason().unwrap_or("Helper setup failed")).uncertain()
        })
    };
    verify(&mut || backstage_daemon::user::setup::launchd::nothing_runs(agent.uid, run))?;
    let pending = controller.quarantine()?;
    let _executors = ExecutorClaims::new(std::slice::from_ref(&pending))?;
    backstage_control::record_executor(worker)?;
    let outcome = (|| {
        complete_setup(&pairing.controller_name, agent, logs, run)?;
        let mut stream = channel.borrow_mut();
        send(&mut *stream, &json!({"ticket":ticket,"complete":true}))?;
        if receive(&mut *stream)?["ok"] != true {
            return Err(problem("Setup acknowledgement was lost").uncertain());
        }
        Ok(())
    })();
    // Closing the channel stops future commands. Retain ownership while any
    // dispatched filesystem/launchd operation finishes after a lost reply.
    drop(channel);
    executor::wait_until_ended(worker);
    if outcome.is_ok() {
        controller.clear_if(&pending)?;
    }
    outcome
}

fn complete_setup(
    controller_name: &str,
    agent: backstage_daemon::user::setup::Agent,
    logs: &Path,
    run: impl Fn(&backstage_daemon::user::setup::Request) -> Result<Value>,
) -> Result<()> {
    let uid = agent.uid;
    run(&backstage_daemon::user::setup::Request::Prepare {
        uid,
        controller: controller_name.to_owned(),
    })?;
    let installed = backstage_client::user::setup::job::install_job(&run, agent, logs)?;
    run(&backstage_daemon::user::setup::Request::ForgetOpener { uid })?;
    if installed["pid"].is_null() {
        run(&backstage_daemon::user::setup::Request::Kickstart { uid })?;
    }
    Ok(())
}

/// Where setup stands for `pairing` in the person's status loop.
pub(super) async fn observe(
    config: &backstage_core::config::Config,
    pairing: backstage_daemon::user::setup::pairing::Pairing,
) -> Value {
    reconcile(
        backstage_daemon::user::setup::pairing::accepted(&pairing),
        backstage_client::user::helper::receipt(pairing.helper_uid),
        pairing,
        async || {
            let client = backstage_client::client::Client::new(config.clone())?;
            backstage_client::user::setup::migrate::managed_job(&client).await
        },
        async |pairing| resume(config, pairing).await,
        || Controller::new(&config.desktop())?.pending(),
    )
    .await
}

pub(super) fn setup_problem(acceptance: &Value) -> Option<String> {
    let error = acceptance["error"].as_str()?.trim_end_matches('.');
    let recovery = acceptance["recovery"].as_str()?;
    Some(format!("{error}. {recovery}"))
}

/// Finish an `accepted` handoff unless `receipt` and today's `job` show it
/// done already, repairing through `resume`.
async fn reconcile(
    accepted: bool,
    receipt: Result<PathBuf>,
    pairing: backstage_daemon::user::setup::pairing::Pairing,
    job: impl AsyncFnOnce() -> Result<backstage_daemon::user::setup::launchd::JobReport>,
    resume: impl AsyncFnOnce(backstage_daemon::user::setup::pairing::Pairing) -> Result<Handoff>,
    pending: impl Fn() -> Result<Vec<String>>,
) -> Value {
    if !accepted {
        return json!({"accepted":false});
    }
    let result = async {
        let receipt = receipt?;
        let expected = serde_json::to_vec(&pairing)?;
        // A receipt acknowledges an earlier handoff, not today's job. A
        // silent daemon cannot confirm it either; retry through the same
        // helper-owned listener and requester-owned transaction in that case.
        if backstage_client::user::helper::handed_over(&receipt, &pairing)
            && job().await.is_ok_and(|job| job.running())
        {
            return Ok(Handoff::Finished);
        }
        if matches!(resume(pairing).await?, Handoff::NoListener) {
            return if pending()?.is_empty() {
                Ok(Handoff::NoListener)
            } else {
                Err(problem("The last setup step may not have finished"))
            };
        }
        backstage_core::files::save_private(&receipt, &expected)?;
        Ok(Handoff::Finished)
    }
    .await;
    match result {
        Ok(Handoff::Finished) => json!({"accepted":true,"complete":true}),
        Ok(Handoff::NoListener) => json!({"accepted":true,"complete":false}),
        Err(error) => json!({"accepted":true,"complete":false,"error":error.error,
        "pending": pending().ok(),
        "recovery": if error.code == Code::Busy {
            "Setup goes on by itself once that has finished."
        } else {
            "Open Backstage in the helper, then return here to retry. Any unfinished setup stays pending until recovery."
        }}),
    }
}

#[cfg(test)]
#[path = "acceptance_tests.rs"]
mod tests;
