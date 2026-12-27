//! What a helper gives up before it sees the first file.
//!
//! Three things work together. Limits keep a broken file from using up the computer.
//! Landlock closes files and the network. The filter of system calls closes what older
//! versions of Landlock leave open, above all sockets, through which a hostile file could
//! ask the desktop to start a program.

use std::io;

use landlock::{
    ABI, Access as _, AccessFs, AccessNet, Ruleset, RulesetAttr as _, RulesetCreatedAttr as _,
    RulesetError, RulesetStatus, Scope, path_beneath_rules,
};
use rustix::process::{
    DumpableBehavior, Resource, Rlimit, Signal, set_dumpable_behavior,
    set_parent_process_death_signal, setrlimit,
};
use seccompiler::{BpfProgram, SeccompAction, SeccompFilter, TargetArch, apply_filter};

use super::Limits;

/// Calls that a program needs only to get out, or at parts of the kernel that often had
/// holes. Refused calls fail, and a library that tries one goes on without it.
const REFUSED: &[i64] = &[
    libc::SYS_socket,
    libc::SYS_connect,
    libc::SYS_bind,
    libc::SYS_listen,
    libc::SYS_execve,
    libc::SYS_execveat,
    libc::SYS_kill,
    libc::SYS_pidfd_open,
    libc::SYS_pidfd_send_signal,
    libc::SYS_ptrace,
    libc::SYS_process_vm_readv,
    libc::SYS_process_vm_writev,
    libc::SYS_io_uring_setup,
    libc::SYS_bpf,
    libc::SYS_perf_event_open,
    libc::SYS_userfaultfd,
    libc::SYS_open_by_handle_at,
    libc::SYS_mount,
    libc::SYS_unshare,
    libc::SYS_setns,
    libc::SYS_add_key,
    libc::SYS_request_key,
    libc::SYS_keyctl,
];

/// Says in words how much the kernel offers. The helper works without some of it, as
/// decoders in Rust are hard to take over in the first place.
pub(super) fn lock(limits: &Limits) -> io::Result<String> {
    // The app may end while a file is being read that never does.
    set_parent_process_death_signal(Some(Signal::KILL))?;
    // A dump would hold pieces of the files. Writing it takes half a second too.
    set_dumpable_behavior(DumpableBehavior::NotDumpable)?;
    limit(Resource::Core, 0)?;
    limit(Resource::As, limits.memory)?;
    // Counts for shared memory as well, which the limit above does not see.
    limit(Resource::Fsize, limits.answer)?;

    let files = close_files(limits).map_err(io::Error::other)?;
    let calls = close_calls().map_err(io::Error::other)?;
    Ok(format!("{files}, {calls}"))
}

fn limit(what: Resource, most: u64) -> io::Result<()> {
    let maximum = Some(most);
    Ok(setrlimit(
        what,
        Rlimit {
            current: maximum,
            maximum,
        },
    )?)
}

/// Older kernels know a part of this, and take what they know.
fn close_files(limits: &Limits) -> Result<&'static str, RulesetError> {
    let abi = ABI::V9;
    let rules = Ruleset::default()
        .handle_access(AccessFs::from_all(abi))?
        .handle_access(AccessNet::from_all(abi))?
        .scope(Scope::from_all(abi))?
        .create()?;
    // Folders that do not exist are left out.
    let readable = path_beneath_rules(&limits.readable, AccessFs::ReadFile | AccessFs::ReadDir);
    let status = rules.add_rules(readable)?.restrict_self()?;
    Ok(match status.ruleset {
        RulesetStatus::FullyEnforced => "files are closed",
        RulesetStatus::PartiallyEnforced => "files are closed in part",
        RulesetStatus::NotEnforced => "files are open",
    })
}

fn close_calls() -> Result<&'static str, seccompiler::Error> {
    // Only the usual processors are known.
    let Ok(processor) = TargetArch::try_from(std::env::consts::ARCH) else {
        return Ok("calls are open");
    };
    let refused = REFUSED.iter().map(|call| (*call, Vec::new())).collect();
    let refuse = SeccompAction::Errno(libc::EPERM.cast_unsigned());
    let filter = SeccompFilter::new(refused, SeccompAction::Allow, refuse, processor);
    let filter: BpfProgram = filter
        .and_then(BpfProgram::try_from)
        .map_err(seccompiler::Error::Backend)?;
    apply_filter(&filter)?;
    Ok("calls are closed")
}
