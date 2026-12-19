//! What the daemon reads of processes, through the kernel, and what it
//! notes of a job's descendants: which left its group, and, once its leader
//! is gone, whether the group is still the job's.
use backstage_core::{
    error::Result,
    process::{self, Info, Instance},
    protocol::Left,
};
use nix::{errno::Errno, sys::signal::Signal, unistd::Pid};
use std::collections::{HashMap, HashSet};

/// The most descendants a job keeps note of.
pub(super) const SEEN_MAX: usize = 256;

/// The kernel as the daemon uses it: process facts, and the one way it
/// signals. Tests stand in for it.
pub(super) trait Kernel: Send + Sync {
    /// `pid` now, whoever's it is; none when there is no such process.
    fn process(&self, pid: i32) -> Result<Option<Info>>;
    /// Every process in group `pgid`, unreaped ones included.
    fn group(&self, pgid: i32) -> Result<Vec<Info>>;
    /// Every process whose effective user ID is `uid`.
    fn of_user(&self, uid: u32) -> Result<Vec<Info>>;
    /// The session `pid` belongs to, when it can be read.
    fn session(&self, pid: i32) -> Option<i32>;
    /// Send `signal` to process group `pgid`.
    fn killpg(&self, pgid: i32, signal: Signal) -> std::result::Result<(), Errno>;
    fn clock_ahead(&self) -> Result<i64>;
}

/// The real kernel.
pub(super) struct Live;

impl Kernel for Live {
    fn process(&self, pid: i32) -> Result<Option<Info>> {
        process::info(pid)
    }

    fn group(&self, pgid: i32) -> Result<Vec<Info>> {
        process::group(pgid)
    }

    fn of_user(&self, uid: u32) -> Result<Vec<Info>> {
        process::of_user(uid)
    }

    fn session(&self, pid: i32) -> Option<i32> {
        process::session(pid)
    }

    fn killpg(&self, pgid: i32, signal: Signal) -> std::result::Result<(), Errno> {
        nix::sys::signal::killpg(Pid::from_raw(pgid), signal)
    }

    fn clock_ahead(&self) -> Result<i64> {
        backstage_core::time::clock_ahead()
    }
}

/// Note in `seen` the descendants of `job` among `processes` (the helper
/// account's): every live member of its group, every process whose parent
/// is one of those or already seen and still the same process, and every
/// process in the job's session. Each started no earlier than the job. At
/// most [`SEEN_MAX`] are kept; once full, those that ended make room. Best
/// effort: a process whose parent exited between two looks is missed.
pub(super) fn observe(
    seen: &mut Vec<Instance>,
    job: &Instance,
    processes: &[Info],
    session_of: impl Fn(i32) -> Option<i32>,
) {
    let alive: HashMap<i32, &Info> = processes
        .iter()
        .map(|process| (process.instance.pid, process))
        .collect();
    let runs = |instance: &Instance| {
        alive
            .get(&instance.pid)
            .is_some_and(|process| process.instance == *instance)
    };
    if seen.len() >= SEEN_MAX {
        seen.retain(runs);
    }
    let add = |seen: &mut Vec<Instance>, instance: Instance| {
        if seen.len() < SEEN_MAX && !seen.contains(&instance) && instance.start >= job.start {
            seen.push(instance);
            true
        } else {
            false
        }
    };
    for member in processes
        .iter()
        .filter(|member| member.pgid == job.pid && !member.zombie)
    {
        add(seen, member.instance);
    }

    // A reporting pass reuses its own census. Session reads, including
    // misses, may be shared within it; later reports and all signal checks
    // still read fresh kernel facts.
    let mut sessions = HashMap::new();
    loop {
        let parents: HashSet<i32> = seen
            .iter()
            .filter(|instance| runs(instance))
            .map(|instance| instance.pid)
            .collect();
        let mut grew = false;
        for process in processes.iter().filter(|process| !process.zombie) {
            let descends = parents.contains(&process.ppid)
                || (process.ppid != 1 && process.ppid == job.pid)
                || *sessions
                    .entry(process.instance.pid)
                    .or_insert_with(|| session_of(process.instance.pid))
                    == Some(job.pid);
            if descends {
                grew |= add(seen, process.instance);
            }
        }
        if !grew || seen.len() >= SEEN_MAX {
            break;
        }
    }
}

/// The processes in `seen` that still run as the same process, as `uid`,
/// outside group `pgid`: they left the job's group.
pub(super) fn left(
    seen: &[Instance],
    processes: &[Info],
    pgid: i32,
    uid: u32,
    read: impl Fn(i32) -> Result<Option<Info>>,
) -> Vec<Left> {
    seen.iter()
        .filter_map(|instance| {
            processes
                .iter()
                .find(|process| process.instance == *instance)
        })
        .filter(|process| !process.zombie && process.owned_by(uid) && process.pgid != pgid)
        .map(|process| as_left(process, &read))
        .collect()
}

/// A process as a report names it.
pub(super) fn as_left(process: &Info, read: impl Fn(i32) -> Result<Option<Info>>) -> Left {
    let leader = read(process.pgid).map(|leader| leader.map(|leader| leader.instance.start));
    Left {
        pid: process.instance.pid,
        name: process.name.clone(),
        pgid: Some(process.pgid),
        start: leader.is_ok().then_some(process.instance.start),
        leader: leader.ok().flatten(),
    }
}
