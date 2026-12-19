use super::{reply::WorkerReply, *};
use backstage_core::files::own_folder;

pub(super) fn requests(stage: &Path, session: Option<u64>) -> Here {
    let Ok(entries) = fs::read_dir(stage) else {
        return Here::MayRun;
    };

    let may_run = entries.into_iter().any(|entry| {
        entry.map_or(true, |entry| {
            entry.file_name().to_string_lossy().starts_with(CHANGE) && !past(&entry.path(), session)
        })
    });
    if may_run { Here::MayRun } else { Here::Idle }
}

fn past(request: &Path, session: Option<u64>) -> bool {
    let before_boot = changed_ms(request)
        .zip(crate::user::capability::boot_time())
        .is_some_and(|(changed, boot)| changed / 1000 < boot);
    let of_session = || {
        let bytes = read_limited(&request.join("packet.json"), MAX_RECORD).ok()?;
        let packet: Packet = decode(&bytes).ok()?;
        Some(packet.expected.security_session_id)
    };
    before_boot
        || session.is_some_and(|session| of_session().is_some_and(|expected| expected != session))
}

pub(super) async fn requests_now(client: &Client, stage: &Path) -> Result<Here> {
    match requests(stage, None) {
        Here::MayRun => Ok(requests(stage, Some(session(client).await?))),
        here => Ok(here),
    }
}

pub(super) async fn session(client: &Client) -> Result<u64> {
    Ok(client.identity().await?.epoch.security_session_id)
}

pub(super) fn may_run(stage: &Path) -> bool {
    requests(stage, None) == Here::MayRun
}

pub(super) const PLAN: &str = "environment-plan-";
const RUN: &str = "environment-run-";
pub(super) const PROFILE: &str = "environment-profile-";

/// Backstage's own plan and request folders beside the shared command, those
/// being made or removed too: named with a valid ID, real folders owned by
/// this account. Anything else there is left alone.
pub fn leftovers(shared: &Path) -> Vec<PathBuf> {
    [PLAN, RUN, STAGING, DISCARDED]
        .iter()
        .flat_map(|prefix| made_as(shared, prefix))
        .map(|(_, folder)| folder)
        .collect()
}

pub(super) fn made_as(parent: &Path, prefix: &str) -> Vec<(String, PathBuf)> {
    let Ok(entries) = fs::read_dir(parent) else {
        return Vec::new();
    };
    entries
        .flatten()
        .filter_map(|entry| {
            let id = entry.file_name().to_str()?.strip_prefix(prefix)?.to_owned();
            let folder = entry.path();
            (validate_id(&id).is_ok() && own_folder(&folder)).then_some((id, folder))
        })
        .collect()
}

/// What a folder being removed is first renamed to, so no command ever sees
/// it half removed; one left behind holds nothing anyone needs.
pub(super) const DISCARDED: &str = ".environment-discarded-";

/// What a stage is made under before it is locked and moved into place, so
/// no command sees it unlocked. It is swept only once older than [`UNUSED`].
const STAGING: &str = ".environment-staging-";

/// Remove a frozen plan the helper no longer needs, called under its lock:
/// it is moved to a discarded name first, so its own name is gone at once
/// and nothing is left there half removed. Where it cannot be moved it is
/// removed where it is.
pub(super) fn discard(stage: &Path) {
    let discarded = stage
        .parent()
        .map(|parent| parent.join(format!("{DISCARDED}{}", backstage_core::files::token())));
    match discarded {
        Some(discarded) if fs::rename(stage, &discarded).is_ok() => {
            let _ = fs::remove_dir_all(discarded);
        }
        _ => {
            let _ = fs::remove_dir_all(stage);
        }
    }
}

/// Remove what a [`discard`] cut short left under a discarded name: Backstage's
/// own real folders, which no command uses once renamed.
pub(super) fn clear_discarded(shared: &Path) {
    for (_, folder) in made_as(shared, DISCARDED) {
        let _ = fs::remove_dir_all(folder);
    }
}

/// How long a frozen plan is kept before the helper is asked whether it is
/// still needed.
pub(super) const UNUSED: Duration = Duration::from_secs(7 * 24 * 60 * 60);

/// How old a plan folder with no plan and no request whose outcome is
/// unknown must be before it is taken for a preview cut short rather than
/// one still being made. A preview holds its folder's lock while it runs,
/// and none takes this long.
pub(super) const STARTING: Duration = Duration::from_secs(10 * 60);

/// Remove what earlier environment commands left behind that nothing can
/// use: [`prune_unused`], [`sweep`] and [`clear_discarded`].
pub(super) fn tidy(client: &Client) {
    if let Ok(output) = client.output_dir() {
        prune_unused(output, PROFILE);
    }
    if let Some(shared) = client.config.identity_probe.parent() {
        prune_unused(shared, RUN);
        prune_unused(shared, STAGING);
        sweep(shared);
        clear_discarded(shared);
    }
}

/// Remove previews cut short, a killed command's: plan folders older than
/// [`STARTING`] with no plan and no request whose outcome is unknown, whose
/// lock nothing holds. They hold only copies of the selected files, which
/// nothing can apply.
pub(super) fn sweep(shared: &Path) {
    for (_, stage) in older(shared, PLAN, STARTING) {
        // Looked at first, so a folder that is kept is never touched, then
        // again under the folder's own lock, which a preview being made holds.
        if !abandoned(&stage) {
            continue;
        }
        let Ok(lock) = lock_stage(&stage) else {
            continue;
        };
        if abandoned(&stage) {
            discard(&stage);
        }

        drop(lock);
    }
}

/// [`tidy`], then remove frozen plans older than UNUSED that the helper
/// never started (it answers that nothing was copied with their ID). Plans
/// applied or undone completely were removed when that finished; one with a
/// retained request (a step whose outcome is unknown), one the helper
/// started, or one it cannot answer for, stays. A plan removed is settled
/// gone wherever a task claimed it.
pub(super) async fn prune(client: &Client, login: &backstage_core::user::User, helper: &str) {
    let Some(shared) = client.config.identity_probe.parent() else {
        return;
    };

    tidy(client);

    let mut removed = Vec::new();
    for (id, stage) in older(shared, PLAN, UNUSED) {
        // Everything below happens under the plan's own lock; a plan in use
        // is skipped.
        let Ok(lock) = lock_stage(&stage) else {
            continue;
        };

        if kept_plan(&stage, &id, login.uid).is_none() {
            continue;
        }
        if !matches!(requests_now(client, &stage).await, Ok(Here::Idle)) {
            continue;
        }

        // A read-only question: has the helper ever started this plan?
        let answer = dispatch(
            client,
            helper,
            &stage,
            Request::Rollback {
                id: id.clone(),
                apply: false,
            },
        )
        .await;
        let there = answer
            .ok()
            .and_then(|answer| WorkerReply::read(&answer).there());
        if there.is_some_and(|there| there == There::NeverStarted) {
            discard(&stage);
            if fs::symlink_metadata(&stage).is_err()
                && let Some(id) = backstage_core::files::Token::parse(&id)
            {
                removed.push(task::Owned::Plan { id });
            }
        }

        drop(lock);
    }
    task::settle_gone(client, &removed);
}

/// Remove the folders in `parent` made as `prefix` older than UNUSED. A
/// command leaves one only when it was stopped or its reply was lost; no
/// command runs longer than ten minutes, so a week-old folder is no longer
/// read.
fn prune_unused(parent: &Path, prefix: &str) {
    for (_, folder) in older(parent, prefix, UNUSED) {
        discard(&folder);
    }
}

/// Backstage's folders in `parent` named with `prefix` and older than `age`,
/// with their IDs.
fn older(parent: &Path, prefix: &str, age: Duration) -> Vec<(String, PathBuf)> {
    made_as(parent, prefix)
        .into_iter()
        .filter(|(_, folder)| {
            fs::symlink_metadata(folder)
                .and_then(|found| found.modified())
                .is_ok_and(|changed| changed.elapsed().is_ok_and(|elapsed| elapsed > age))
        })
        .collect()
}

/// Whether `stage` is a preview cut short: copies of the selected files but
/// no plan, so nothing can apply it, and no request whose outcome is
/// unknown, so the helper has nothing to recover from it.
fn abandoned(stage: &Path) -> bool {
    !planned(stage) && !may_run(stage)
}

/// The plan frozen in `stage`, when one reads and it is for this ID and helper.
pub(super) fn kept_plan(stage: &Path, id: &str, uid: u32) -> Option<Plan> {
    read_limited(&stage.join("plan.json"), MAX_RECORD)
        .ok()
        .and_then(|bytes| decode::<Plan>(&bytes).ok())
        .filter(|plan| plan.id == id && plan.uid == uid)
}

/// The folder beside the shared command, where plans and requests are kept.
pub(super) fn shared_folder(client: &Client) -> Result<&Path> {
    client
        .config
        .identity_probe
        .parent()
        .ok_or_else(|| problem("Missing shared directory"))
}

pub(super) fn stage_path(client: &Client, id: &str) -> Result<PathBuf> {
    validate_id(id)?;

    let parent = shared_folder(client)?;
    let directory =
        directory(parent, false)?.ok_or_else(|| problem("Shared staging directory is missing"))?;
    installation_parent(&directory)?;

    if has_acl(parent)? {
        return Err(problem("Shared staging parent must not have an ACL"));
    }

    Ok(parent.join(format!("{PLAN}{id}")))
}

/// A new request folder's place, for a request that belongs to no plan.
pub(super) fn request_stage(client: &Client) -> Result<PathBuf> {
    let id = backstage_core::files::token();
    Ok(stage_path(client, &id)?.with_file_name(format!("{RUN}{id}")))
}

/// The plan folder at `stage` locked, made first when it is not there, and
/// whether it was made.
pub(super) fn open_stage(stage: &Path, helper: &str) -> Result<(LockFile, bool)> {
    let created = directory(stage, false)?.is_none();
    let lock = if created {
        create_locked_stage(stage, helper)?
    } else {
        lock_stage(stage)?
    };
    Ok((lock, created))
}

/// Make a private folder the helper may read, or nothing.
pub(super) fn create_stage(stage: &Path, helper: &str) -> Result<()> {
    fs::DirBuilder::new()
        .mode(0o700)
        .create(stage)
        .map_err(|error| Error::writing(stage, error))?;

    let shared = remove_inherited_acl(stage).and_then(|()| allow_helper(stage, helper, true));
    if shared.is_err() {
        let _ = fs::remove_dir(stage);
    }

    shared
}

/// Make a private folder the helper may read at `stage`, holding its lock.
/// It is made and locked under a name no sweep looks at, then moved into
/// place, so no other command ever finds it unlocked.
fn create_locked_stage(stage: &Path, helper: &str) -> Result<LockFile> {
    create_locked_stage_with(stage, helper, |_| {})
}

/// [`create_locked_stage`], calling `made` with the folder once it is made
/// and before it is locked.
fn create_locked_stage_with(
    stage: &Path,
    helper: &str,
    made: impl FnOnce(&Path),
) -> Result<LockFile> {
    let parent = stage
        .parent()
        .ok_or_else(|| problem("Missing shared directory"))?;
    let staging = parent.join(format!("{STAGING}{}", backstage_core::files::token()));
    create_stage(&staging, helper)?;
    made(&staging);

    let placed = lock_stage(&staging).and_then(|lock| {
        fs::rename(&staging, stage)
            .map(|()| lock)
            .map_err(|error| Error::writing(stage, error))
    });
    if placed.is_err() {
        let _ = fs::remove_dir_all(&staging);
    }

    placed
}

pub(super) fn lock_stage(stage: &Path) -> Result<LockFile> {
    let directory = directory(stage, false)?.ok_or_else(|| problem("Frozen plan is missing"))?;
    installation_parent(&directory)?;

    if directory.metadata()?.mode() & 0o7777 != 0o700 {
        return Err(problem("Frozen plan directory is not private"));
    }

    let lock = open_regular(&stage.join("controller.lock"), true)?
        .ok_or_else(|| problem("Plan lock is missing"))?;
    validate_private(&lock, false)?;

    let lock = LockFile(lock);
    // A listing holds a shared lock for an instant.
    backstage_core::files::lock_within(
        &lock,
        backstage_core::files::Lock::Exclusive,
        STAGE_PATIENCE,
    )
    .map_err(|backstage_core::files::Held(cause)| {
        problem("This environment plan is already running").with_source(cause)
    })?;

    Ok(lock)
}

/// What a request folder that may change the helper is named with: one
/// left behind holds a step whose outcome is not known yet.
const CHANGE: &str = "request-";

/// What a read-only request folder is named with: one left behind (its
/// command killed mid-read) holds nothing to recover.
pub(super) const READ: &str = "read-";

pub(crate) async fn freeze(
    client: &Client,
    login: &backstage_core::user::User,
    manifest: &Path,
    selections: Vec<Selection>,
    apply_now: bool,
) -> Result<Value> {
    if selections.is_empty() || selections.len() > MAX_SELECTIONS {
        return Err(problem("Select 1–32 files"));
    }

    unique_targets(selections.iter().map(|file| file.target.as_path()))?;
    // Before the helper is asked anything: the person's sign-ins and secrets never reach it, by the path given or the
    // one it leads to. Each source is checked once more as it is read.
    let given = selections
        .iter()
        .map(|file| source_path(manifest, &file.source))
        .collect::<Result<Vec<_>>>()?;
    crate::credential_files::refuse(given.iter().map(PathBuf::as_path))?;
    client.identity().await?;

    let helper = helper_name(login.uid)?;
    freeze_as(client, login, &helper, manifest, selections, apply_now).await
}

/// Where a selection's `source` is: as given when absolute, else beside `manifest`.
fn source_path(manifest: &Path, source: &Path) -> Result<PathBuf> {
    if source.is_absolute() {
        return Ok(source.to_path_buf());
    }
    Ok(manifest
        .parent()
        .ok_or_else(|| problem("Missing manifest parent"))?
        .join(source))
}

/// [`freeze`] for the second login `login`, whose account ACLs name
/// `helper`, once the helper is verified.
pub(super) async fn freeze_as(
    client: &Client,
    login: &backstage_core::user::User,
    helper: &str,
    manifest: &Path,
    selections: Vec<Selection>,
    apply_now: bool,
) -> Result<Value> {
    prune(client, login, helper).await;

    let id = backstage_core::files::token();
    let stage = stage_path(client, &id)?;
    // Held while the preview is made, so no other command sweeps the stage
    // as a preview cut short before its plan is written.
    let lock = create_locked_stage(&stage, helper)?;

    let result = async {
        let mut files = Vec::new();
        let mut total = 0;

        for (index, file) in selections.into_iter().enumerate() {
            let given = source_path(manifest, &file.source)?;
            let source = fs::canonicalize(&given)?;
            // Checked again as it is read, as given and where it leads: a link changed, or a source made, since the
            // first check counts too.
            crate::credential_files::refuse([given.as_path(), source.as_path()])?;
            let bytes = read_limited(&source, MAX_FILE)?;
            crate::credential_files::refuse_bytes(&source, &bytes)?;
            total += bytes.len() as u64;

            if total > MAX_FILE {
                return Err(problem("Selected files exceed the aggregate 128 MiB limit"));
            }

            let source = stage.join(format!("payload-{index}"));
            atomic_write(&source, &bytes, 0o600)?;
            allow_helper(&source, helper, false)?;

            files.push(Payload {
                source,
                target: file.target,
                sha256: digest(&bytes),
                executable: file.executable,
            });
        }

        let mut result = dispatch(
            client,
            helper,
            &stage,
            Request::Preview {
                id: id.clone(),
                files,
            },
        )
        .await?;
        if WorkerReply::read(&result).ok == Some(false) && result["plan"].is_null() {
            return Ok(result);
        }

        let plan = result
            .as_object_mut()
            .and_then(|result| result.remove("plan"))
            .unwrap_or(Value::Null);
        let plan: Plan = serde_json::from_value(plan)
            .map_err(|cause| problem("Invalid environment record or schema").with_source(cause))?;
        if plan.id != id || plan.uid != login.uid {
            return Err(problem("Preview returned a different plan identity"));
        }

        atomic_write(
            &stage.join("plan.json"),
            &serde_json::to_vec_pretty(&plan)?,
            0o600,
        )?;
        claim_plan(client, &id);

        result["retainedPlan"] = json!(stage);
        atomic_write(
            &stage.join("last-result.json"),
            &serde_json::to_vec_pretty(&result)?,
            0o600,
        )?;

        Ok(result)
    }
    .await;

    let result = previewed(result, &id, &stage);
    // The apply takes the plan's lock itself.
    drop(lock);
    match result {
        Ok(result) if apply_now && WorkerReply::read(&result).ok == Some(true) => {
            apply_frozen(client, login, helper, &id).await
        }
        result => result,
    }
}

/// A preview's result, with its stage kept only when it holds a plan. A
/// preview reads and changes nothing, so a stage it never wrote a plan into
/// (a refusal or an error on the way) can never be applied, and is removed
/// with its copies of the selected files.
fn previewed(result: Result<Value>, id: &str, stage: &Path) -> Result<Value> {
    if !planned(stage) {
        discard(stage);
    }
    retained(result, id, stage)
}

/// Whether `stage` holds a frozen plan, or may: one that cannot be looked
/// for counts as there, so it is never removed for want of a plan.
pub(super) fn planned(stage: &Path) -> bool {
    stage.join("plan.json").try_exists().unwrap_or(true)
}

pub(super) async fn apply_frozen(
    client: &Client,
    login: &backstage_core::user::User,
    helper: &str,
    plan_id: &str,
) -> Result<Value> {
    let stage = stage_path(client, plan_id)?;
    if directory(&stage, false)?.is_none() {
        return Err(problem(format!(
            "There is no plan {plan_id} to apply: it was applied completely, or never made. \
             To undo an applied plan, run backstage environment rollback {plan_id} --apply."
        )));
    }

    let lock = lock_stage(&stage)?;
    let plan: Plan = decode(&read_limited(&stage.join("plan.json"), MAX_RECORD)?)?;
    if plan.id != plan_id || plan.uid != login.uid {
        return Err(problem(
            "Frozen plan belongs to a different helper or plan ID",
        ));
    }

    // Claimed again for a plan another task previewed, before the helper
    // is asked.
    if let Some(id) = backstage_core::files::Token::parse(plan_id) {
        Claims::of(client).claim_before_copying(&[task::Owned::Plan { id }], task::State::Made)?;
    }
    let result = dispatch(client, helper, &stage, Request::Apply { plan }).await;
    // Discarded while still locked, so nothing else can start on it.
    if settled(&result, Phase::Applied) {
        discard(&stage);
    }

    drop(lock);
    operation(retained(result, plan_id, &stage), "apply")
}

/// Note that the command's task previewed plan `plan_id`. A claim that
/// cannot be written changes nothing: applying the plan claims it again.
fn claim_plan(client: &Client, plan_id: &str) {
    if let Some(id) = backstage_core::files::Token::parse(plan_id) {
        let _ = Claims::of(client).claim(&task::Owned::Plan { id }, task::State::Made);
    }
}

/// Whether a rollback's working folder can go. An undo that finished needs
/// no plan. A folder the rollback made itself holds no plan either (only its
/// lock), so it goes once no request in it is left unconfirmed, whatever
/// the helper answered: an undo that stopped part way resumes from the
/// helper's own records.
pub(super) fn rolled_back(
    result: &Result<Value>,
    apply: bool,
    created: bool,
    stage: &Path,
) -> bool {
    (apply && settled(result, Phase::RolledBack)) || (created && !may_run(stage))
}

/// Name what `stage` still holds: a frozen plan, or only requests whose
/// outcome is unknown (kept as evidence), or nothing once it is gone.
pub(super) fn retained(mut result: Result<Value>, id: &str, stage: &Path) -> Result<Value> {
    let plan = planned(stage);
    let kept = stage.exists();

    match &mut result {
        Ok(value) => {
            value["retainedPlan"] = if plan { json!(stage) } else { Value::Null };
            if kept && !plan {
                value["retainedRequest"] = json!(stage);
            }
            value["planId"] = json!(id);
        }
        Err(error) if plan => error.error.push_str(&format!(
            " Frozen plan {id} retained at {}.",
            stage.display()
        )),
        Err(error) if kept => error
            .error
            .push_str(&format!(" Retained request: {}.", stage.display())),
        Err(_) => {}
    }

    result
}

/// How long a plan's lock that looks held is tried again.
const STAGE_PATIENCE: Duration = Duration::from_millis(250);

/// Send a request with the usual helper-command timeout.
pub(super) async fn dispatch(
    client: &Client,
    helper: &str,
    stage: &Path,
    request: Request,
) -> Result<Value> {
    dispatch_as(
        client,
        None,
        helper,
        stage,
        request,
        crate::client::RUN_TIMEOUT,
    )
    .await
}

/// Each invocation gets immutable arguments and a fresh session pin. Mutating
/// requests and their binary remain available whenever the reply is uncertain;
/// a request that was never sent leaves nothing behind. A request that only
/// reads takes no control and leaves nothing pending. The worker is stopped
/// after `timeout`.
pub(super) async fn dispatch_as(
    client: &Client,
    held: Option<&Ownership>,
    helper: &str,
    stage: &Path,
    request: Request,
    timeout: Duration,
) -> Result<Value> {
    let mutating = request.changes_helper();
    let raw_output = request.command_output();
    // A preview only reads in the helper: like any other inspection it
    // takes no control and records nothing pending, so a lost reply leaves
    // no recovery behind. A change reads the helper under control, so a
    // wait for it never leaves the packet expecting a helper that has since
    // restarted.
    let taken = (mutating && held.is_none())
        .then(|| client.controller.acquire(false))
        .transpose()?;
    let ownership = held.filter(|_| mutating).or(taken.as_ref());
    let packet = Packet {
        version: 1,
        expected: Identity::from_epoch(&client.identity().await?.epoch),
        request,
    };

    let kind = if mutating { CHANGE } else { READ };
    let name = format!("{kind}{}", backstage_core::files::token());
    let invocation = stage.join(&name);
    create_stage(&invocation, helper)?;

    let argv = match stage_request(&invocation, helper, &packet, mutating) {
        Ok(argv) => argv,
        Err(error) => {
            let _ = fs::remove_dir_all(&invocation);
            return Err(error);
        }
    };

    let result = match ownership {
        None => client
            .run(argv, Run::inspect().within(timeout))
            .await
            .and_then(|reply| decode_reply(&reply, false, &name)),
        Some(ownership) => change(client, ownership, argv, timeout, raw_output, &name).await,
    };

    if !delivery_uncertain(&result) {
        // A complete child reply means its immutable request is no longer in use.
        let _ = fs::remove_dir_all(&invocation);
    }

    result
}

/// Run the worker request `name` that changes the helper, under control the
/// caller holds. It stays pending until a reply shows what it did; `raw_output`
/// passes a command's own output through.
async fn change(
    client: &Client,
    ownership: &Ownership,
    argv: Vec<String>,
    timeout: Duration,
    raw_output: bool,
    name: &str,
) -> Result<Value> {
    // A process exit does not acknowledge the environment mutation.
    let generation = client.controller.quarantine()?;
    let result = match client.run_owned_within(ownership, argv, timeout).await {
        Ok(reply) if reply["ok"] == false => Err(backstage_core::transport::refusal(&reply)),
        Ok(reply) if raw_output => refused(reply, name),
        Ok(reply) => decode_reply(&reply, true, name),
        Err(error) => Err(error),
    };

    if !delivery_uncertain(&result) {
        client.controller.clear_if(&generation)?;
    }

    result
}

/// Write one request (its packet and, for a loose build, the executable that
/// runs it) into `invocation`: the argv that runs it in the helper.
fn stage_request(
    invocation: &Path,
    helper: &str,
    packet: &Packet,
    mutating: bool,
) -> Result<Vec<String>> {
    // Backstage.app's executable is sealed with its bundle, so a copy would
    // fail its signature: the helper runs the app's own executable. A loose
    // build is copied, so its request keeps the binary it was made with.
    let source = fs::canonicalize(std::env::current_exe()?)?;
    let executable = if backstage_core::app_bundle::app_of(&source).is_some()
        && backstage_core::app_bundle::reachable_by_others(&source)
    {
        source
    } else {
        let executable = invocation.join("backstage");
        atomic_write(&executable, &read_limited(&source, MAX_FILE)?, 0o700)?;
        allow_helper(&executable, helper, true)?;
        executable
    };

    let path = invocation.join("packet.json");
    atomic_write(&path, &serde_json::to_vec(packet)?, 0o600)?;
    allow_helper(&path, helper, false)?;

    let mut argv = vec![
        executable.to_string_lossy().into_owned(),
        "environment-worker".into(),
        path.to_string_lossy().into_owned(),
    ];

    if mutating {
        argv.push("--apply".into());
    }

    Ok(argv)
}

#[cfg(test)]
#[path = "stage_tests.rs"]
mod tests;
