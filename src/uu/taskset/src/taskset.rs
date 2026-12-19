// This file is part of the uutils util-linux package.
//
// For the full copyright and license information, please view the LICENSE
// file that was distributed with this source code.

use clap::builder::ValueParser;
use clap::{Arg, ArgAction, Command, crate_version};
use uucore::{error::UResult, format_usage};

#[cfg(target_os = "linux")]
use nix::errno::Errno;
#[cfg(target_os = "linux")]
use nix::sched::{CpuSet, sched_getaffinity, sched_setaffinity};
#[cfg(target_os = "linux")]
use nix::unistd::Pid;
#[cfg(target_os = "linux")]
use std::ffi::{OsStr, OsString};
#[cfg(target_os = "linux")]
use std::path::Path;
#[cfg(target_os = "linux")]
use uucore::error::UIoError;

mod options {
    pub const PID: &str = "pid";
    pub const CPU_LIST: &str = "cpu-list";
    pub const ALL_TASKS: &str = "all-tasks";
    pub const ARGS: &str = "args";
}

const ABOUT: &str = "\
Set or retrieve a process's CPU affinity.

Without -p/--pid, sets the CPU affinity to mask and executes command.
With -p/--pid, gets or sets the affinity of an existing process by PID.
With -a/--all-tasks, operates on all threads of the given PID.
With -c/--cpu-list, mask is interpreted as a CPU list instead of a hex mask.

Mask formats (without -c/--cpu-list):
 - hex with optional prefix: 0xff, 0xFF, ff
 - comma-separated hex groups as in /proc/<pid>/status: 00000001,00000000

CPU list format (with -c/--cpu-list):
 - individual CPUs and ranges: 0, 0-3, 0,2-5
 - with stride: 0-6:2 (every 2nd CPU from 0 to 6)";
const USAGE: &str = "\
{} [options] mask command [argument...]
{} [options] -p [mask] pid";

#[cfg(target_os = "linux")]
#[derive(Debug, thiserror::Error)]
enum TasksetError {
    #[error("invalid hex mask: '{0}'")]
    InvalidHexMask(String),
    #[error("invalid CPU list: '{0}'")]
    InvalidCpuList(String),
    // nix::sched::CpuSet wraps fixed-size libc::cpu_set_t (1024 CPUs), unlike
    // util-linux's dynamic CPU_ALLOC; CPUs >= 1024 fail here, and -p fails with
    // EINVAL on kernels with nr_cpu_ids > 1024.
    #[error("CPU index out of range: {0}")]
    CpuIndexOutOfRange(usize),
    #[error("invalid PID: '{0}'")]
    InvalidPid(String),
    #[error("failed to get pid {0}'s affinity: {desc}", desc = .1.desc())]
    GetAffinityFailed(Pid, Errno),
    #[error("failed to set pid {0}'s affinity: {desc}", desc = .1.desc())]
    SetAffinityFailed(Pid, Errno),
    #[error("{0}")]
    Io(UIoError),
}

#[cfg(target_os = "linux")]
impl From<std::io::Error> for TasksetError {
    fn from(err: std::io::Error) -> Self {
        Self::Io(UIoError::from(err))
    }
}

#[cfg(target_os = "linux")]
impl uucore::error::UError for TasksetError {
    fn code(&self) -> i32 {
        1
    }
}

pub fn uu_app() -> Command {
    Command::new(uucore::util_name())
        .version(crate_version!())
        .about(ABOUT)
        .override_usage(format_usage(USAGE))
        .infer_long_args(true)
        .arg(
            Arg::new(options::PID)
                .short('p')
                .long("pid")
                .action(ArgAction::SetTrue)
                .help("operate on an existing PID"),
        )
        .arg(
            Arg::new(options::CPU_LIST)
                .short('c')
                .long("cpu-list")
                .action(ArgAction::SetTrue)
                .help("display and specify CPUs in list format"),
        )
        .arg(
            Arg::new(options::ALL_TASKS)
                .short('a')
                .long("all-tasks")
                .action(ArgAction::SetTrue)
                .help("operate on all tasks (threads) of the given PID"),
        )
        .arg(
            Arg::new(options::ARGS)
                .value_parser(ValueParser::os_string())
                .trailing_var_arg(true)
                .num_args(0..),
        )
}

#[cfg(target_os = "linux")]
#[uucore::main]
pub fn uumain(args: impl uucore::Args) -> UResult<()> {
    use std::os::unix::process::CommandExt;
    use uucore::error::USimpleError;

    let matches = uu_app().try_get_matches_from(args)?;

    let use_list = matches.get_flag(options::CPU_LIST);
    let pid_mode = matches.get_flag(options::PID);
    let all_tasks = matches.get_flag(options::ALL_TASKS);

    let positional: Vec<&OsStr> = matches
        .get_many::<OsString>(options::ARGS)
        .unwrap_or_default()
        .map(OsString::as_os_str)
        .collect();

    let label = if use_list {
        "affinity list"
    } else {
        "affinity mask"
    };
    let parse_mask = |mask_os: &OsStr| -> Result<CpuSet, TasksetError> {
        let s = mask_os.to_str().ok_or_else(|| {
            let lossy = mask_os.to_string_lossy().into_owned();
            if use_list {
                TasksetError::InvalidCpuList(lossy)
            } else {
                TasksetError::InvalidHexMask(lossy)
            }
        })?;
        if use_list {
            parse_cpu_list(s)
        } else {
            parse_hex_mask(s)
        }
    };
    let fmt = if use_list {
        format_cpu_list
    } else {
        format_hex_mask
    };

    if pid_mode {
        let (mask_os, pid_os) = match positional.as_slice() {
            [] => return Err(USimpleError::new(1, "missing argument: PID")),
            [pid_os] => (None, *pid_os),
            [mask_os, pid_os] => (Some(*mask_os), *pid_os),
            _ => return Err(USimpleError::new(1, "too many arguments")),
        };
        let pid_str = pid_os
            .to_str()
            .ok_or_else(|| TasksetError::InvalidPid(pid_os.to_string_lossy().into_owned()))?;
        let pid = parse_pid(pid_str)?;
        let new_set = mask_os.map(parse_mask).transpose()?;
        let pids = if all_tasks {
            read_task_pids(format!("/proc/{pid}/task"))?
        } else {
            vec![pid]
        };
        for p in pids {
            let old_set = match sched_getaffinity(p) {
                Ok(s) => s,
                // When operating on all tasks, a thread may exit between the time
                // we read its PID from /proc and the time we call sched_getaffinity
                // or sched_setaffinity. Ignore ESRCH (No such process) in this case.
                Err(Errno::ESRCH) if all_tasks => continue,
                Err(e) => return Err(TasksetError::GetAffinityFailed(p, e).into()),
            };
            println!("pid {p}'s current {label}: {}", fmt(&old_set));
            if let Some(ref new_set) = new_set {
                match sched_setaffinity(p, new_set) {
                    Ok(_) => {}
                    // Thread exited between getaffinity and setaffinity.
                    // We already printed "current" for this thread; "new"
                    // is skipped. This is an unavoidable TOCTOU race.
                    Err(Errno::ESRCH) if all_tasks => continue,
                    Err(e) => return Err(TasksetError::SetAffinityFailed(p, e).into()),
                }
                // Re-read from the kernel (matching util-linux) so the printed
                // value reflects the effective mask after kernel clamping.
                let updated_set = match sched_getaffinity(p) {
                    Ok(s) => s,
                    Err(Errno::ESRCH) if all_tasks => continue,
                    Err(e) => return Err(TasksetError::GetAffinityFailed(p, e).into()),
                };
                println!("pid {p}'s new {label}: {}", fmt(&updated_set));
            }
        }
    } else {
        // Note: --all-tasks is silently ignored in exec mode (no -p). This is
        // surprising, but matches util-linux behavior: there is no existing
        // process to enumerate threads for; the affinity is set on the current
        // process before exec, which has only one thread.
        match positional.as_slice() {
            [] | [_] => {
                return Err(USimpleError::new(1, "mask/list and command required"));
            }
            [mask_os, command, rest @ ..] => {
                let set = parse_mask(mask_os)?;
                // Pid::from_raw(0) means "this process" to sched_setaffinity.
                // The affinity is inherited across exec, so the launched
                // command starts with it already set.
                sched_setaffinity(Pid::from_raw(0), &set)
                    .map_err(|e| TasksetError::SetAffinityFailed(Pid::this(), e))?;
                // exec() replaces the current process image and never returns
                // on success; if it returns at all, it's an error.
                let err = std::process::Command::new(command).args(rest).exec();
                let code = if err.kind() == std::io::ErrorKind::NotFound {
                    127
                } else {
                    126
                };
                return Err(USimpleError::new(
                    code,
                    format!(
                        "failed to execute {}: {}",
                        command.to_string_lossy(),
                        UIoError::from(err)
                    ),
                ));
            }
        }
    }

    Ok(())
}

#[cfg(not(target_os = "linux"))]
#[uucore::main]
pub fn uumain(args: impl uucore::Args) -> UResult<()> {
    let _matches = uu_app().try_get_matches_from(args)?;
    Err(uucore::error::USimpleError::new(
        1,
        "`taskset` is available only on Linux.",
    ))
}

#[cfg(target_os = "linux")]
fn parse_pid(s: &str) -> Result<Pid, TasksetError> {
    // util-linux allows leading whitespace but rejects trailing whitespace
    // (probably because it uses strtol). We deviate from this
    // by rejecting both leading and trailing whitespace.
    // TODO: decide if we want to be bug/wart compatible with util-linux here.
    let raw: i32 = s
        .parse()
        .map_err(|_| TasksetError::InvalidPid(s.to_owned()))?;
    // In sched_getaffinity/sched_setaffinity pid 0 means the current process,
    // but we need the real PID for output messages and /proc/<pid>/task.
    Ok(if raw == 0 {
        Pid::this()
    } else {
        Pid::from_raw(raw)
    })
}

#[cfg(target_os = "linux")]
fn parse_hex_mask(s: &str) -> Result<CpuSet, TasksetError> {
    let invalid = || TasksetError::InvalidHexMask(s.to_owned());
    // Strip optional 0x/0X prefix before handling comma separators so inputs
    // like "0,x1" are rejected rather than becoming "0x1".
    let hex = s
        .strip_prefix("0x")
        .or_else(|| s.strip_prefix("0X"))
        .unwrap_or(s);

    // Comma-separated groups (e.g. "00000001,00000000") are produced by
    // /proc/<pid>/status; reject empty inputs and empty comma-separated groups.
    if hex.is_empty() || hex.split(',').any(str::is_empty) {
        return Err(invalid());
    }

    let mut set = CpuSet::new();
    let mut nibble_idx = 0usize;
    for c in hex.chars().rev() {
        if c == ',' {
            continue;
        }
        let nibble = c.to_digit(16).ok_or_else(invalid)?;
        for bit in 0..4u32 {
            if nibble & (1 << bit) != 0 {
                let cpu = nibble_idx * 4 + bit as usize;
                set.set(cpu)
                    .map_err(|_| TasksetError::CpuIndexOutOfRange(cpu))?;
            }
        }
        nibble_idx += 1;
    }
    Ok(set)
}

#[cfg(target_os = "linux")]
fn parse_cpu_num(s: &str) -> Option<usize> {
    // Reject empty strings and leading '+' (which usize::from_str accepts);
    // util-linux requires ASCII digits only.
    if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    s.parse().ok()
}

#[cfg(target_os = "linux")]
fn parse_cpu_list(s: &str) -> Result<CpuSet, TasksetError> {
    let invalid = || TasksetError::InvalidCpuList(s.to_owned());
    let mut set = CpuSet::new();
    // util-linux rejects whitespace or empty elements in CPU lists.
    for element in s.split(',') {
        if let Some((start_str, rest)) = element.split_once('-') {
            let (end_str, stride) = if let Some((end, stride_str)) = rest.split_once(':') {
                let stride = parse_cpu_num(stride_str).ok_or_else(invalid)?;
                if stride == 0 {
                    return Err(invalid());
                }
                (end, stride)
            } else {
                (rest, 1)
            };
            let start = parse_cpu_num(start_str).ok_or_else(invalid)?;
            let end = parse_cpu_num(end_str).ok_or_else(invalid)?;
            if start > end {
                return Err(invalid());
            }
            for cpu in (start..=end).step_by(stride) {
                set.set(cpu)
                    .map_err(|_| TasksetError::CpuIndexOutOfRange(cpu))?;
            }
        } else {
            let cpu = parse_cpu_num(element).ok_or_else(invalid)?;
            set.set(cpu)
                .map_err(|_| TasksetError::CpuIndexOutOfRange(cpu))?;
        }
    }
    Ok(set)
}

#[cfg(target_os = "linux")]
fn format_hex_mask(set: &CpuSet) -> String {
    let max_cpu = (0..CpuSet::count())
        .rev()
        .find(|&i| set.is_set(i).unwrap_or(false));

    let num_nibbles = max_cpu.map(|m| m / 4 + 1).unwrap_or(1);

    (0..num_nibbles)
        .rev()
        .map(|i| {
            let mut nibble: u8 = 0;
            for bit in 0..4 {
                if set.is_set(i * 4 + bit).unwrap_or(false) {
                    nibble |= 1 << bit;
                }
            }
            format!("{nibble:x}")
        })
        .collect()
}

#[cfg(target_os = "linux")]
fn format_cpu_list(set: &CpuSet) -> String {
    let cpus: Vec<usize> = (0..CpuSet::count())
        .filter(|&i| set.is_set(i).unwrap_or(false))
        .collect();

    if cpus.is_empty() {
        return String::new();
    }

    let mut ranges: Vec<String> = Vec::new();
    let mut i = 0;

    while i < cpus.len() {
        let a = cpus[i];
        if i + 1 == cpus.len() {
            ranges.push(a.to_string());
            break;
        }

        let step = cpus[i + 1] - a;
        let mut j = i + 1;
        while j + 1 < cpus.len() && cpus[j + 1] - cpus[j] == step {
            j += 1;
        }
        let b = cpus[j];

        if b - a == step {
            // Two-element run: emit a as singleton and put b back for the
            // next iteration. This naturally handles the singleton-before-stride
            // case: e.g. [0,1,3,5] → "0,1-5:2" not "0-1,3,5".
            ranges.push(a.to_string());
            i += 1;
        } else if step == 1 {
            ranges.push(format!("{a}-{b}"));
            i = j + 1;
        } else {
            ranges.push(format!("{a}-{b}:{step}"));
            i = j + 1;
        }
    }

    ranges.join(",")
}

/// Read task PIDs from a directory of numeric-named entries.
///
/// In production use, `task_dir` is `/proc/<pid>/task`, which the Linux kernel
/// populates with one subdirectory per thread, each named by its TID (thread
/// ID). See proc(5) for details.
///
/// Accepts any path so tests can pass a tempdir instead of /proc/<pid>/task.
#[cfg(target_os = "linux")]
fn read_task_pids(task_dir: impl AsRef<Path>) -> Result<Vec<Pid>, TasksetError> {
    let pids = std::fs::read_dir(task_dir)?
        .map(|entry| {
            let entry = entry?;
            let name = entry.file_name();
            let tid: i32 = name
                .to_str()
                .and_then(|s| s.parse().ok())
                .ok_or_else(|| std::io::Error::other(format!("unexpected task entry: {name:?}")))?;
            Ok(Pid::from_raw(tid))
        })
        .collect::<Result<Vec<_>, std::io::Error>>()?;
    Ok(pids)
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;

    #[test]
    fn test_parse_pid_plain() {
        assert_eq!(parse_pid("123").unwrap(), Pid::from_raw(123));
        assert!(parse_pid("abc").is_err());
    }

    #[test]
    fn test_parse_pid_zero() {
        assert_eq!(parse_pid("0").unwrap(), Pid::this());
    }

    #[test]
    fn test_parse_pid_whitespace() {
        // util-linux allows leading whitespace but rejects trailing
        // (probably because it uses strtol).
        // We intentionally deviate and reject both (see TODO in parse_pid).
        assert!(parse_pid(" 123").is_err());
        assert!(parse_pid("123 ").is_err());
    }

    #[test]
    fn test_parse_cpu_list_whitespace() {
        // util-linux rejects whitespace within each element.
        assert!(parse_cpu_list("0, 1").is_err());
    }

    #[test]
    fn test_parse_cpu_list_empty_elements() {
        // util-linux rejects trailing/double commas.
        assert!(parse_cpu_list("0,,1").is_err());
        assert!(parse_cpu_list("0,").is_err());
        assert!(parse_cpu_list(",0").is_err());
    }

    #[test]
    fn test_parse_hex_mask_with_prefix() {
        let set = parse_hex_mask("0x3").unwrap();
        assert!(set.is_set(0).unwrap());
        assert!(set.is_set(1).unwrap());
        assert!(!set.is_set(2).unwrap());
    }

    #[test]
    fn test_parse_hex_mask_with_commas() {
        // Comma-separated groups as produced by /proc/<pid>/status
        let set = parse_hex_mask("00000001,00000000").unwrap();
        assert!(set.is_set(32).unwrap());
        assert!(!set.is_set(0).unwrap());

        // Single group with comma still works
        let set = parse_hex_mask("0,0000003").unwrap();
        assert!(set.is_set(0).unwrap());
        assert!(set.is_set(1).unwrap());
        assert!(!set.is_set(2).unwrap());
    }

    #[test]
    fn test_parse_hex_mask_without_prefix() {
        let set = parse_hex_mask("f").unwrap();
        for i in 0..4 {
            assert!(set.is_set(i).unwrap());
        }
        assert!(!set.is_set(4).unwrap());
    }

    #[test]
    fn test_parse_hex_mask_uppercase_prefix() {
        let set = parse_hex_mask("0XFF").unwrap();
        for i in 0..8 {
            assert!(set.is_set(i).unwrap());
        }
    }

    #[test]
    fn test_parse_hex_mask_zero() {
        let set = parse_hex_mask("0x0").unwrap();
        for i in 0..8 {
            assert!(!set.is_set(i).unwrap());
        }
    }

    #[test]
    fn test_parse_hex_mask_invalid() {
        for bad in [
            "", "0x", "0X", ",", ",,", ",1", "1,", "1,,2", "0,x1", "0xgg", "xyz",
        ] {
            assert!(
                parse_hex_mask(bad).is_err(),
                "expected '{bad}' to be rejected"
            );
        }
    }

    #[test]
    fn test_parse_hex_mask_leading_zeros_beyond_cpuset() {
        let mask = format!("{}1", "0".repeat(300));
        let set = parse_hex_mask(&mask).unwrap();
        assert!(set.is_set(0).unwrap());
        assert!(!set.is_set(1).unwrap());
    }

    #[test]
    fn test_parse_cpu_index_out_of_range() {
        assert!(matches!(
            parse_cpu_list("1024"),
            Err(TasksetError::CpuIndexOutOfRange(1024))
        ));
        let mask = format!("1{}", "0".repeat(256));
        assert!(matches!(
            parse_hex_mask(&mask),
            Err(TasksetError::CpuIndexOutOfRange(1024))
        ));
    }

    #[test]
    fn test_parse_cpu_list_single() {
        let set = parse_cpu_list("0").unwrap();
        assert!(set.is_set(0).unwrap());
        assert!(!set.is_set(1).unwrap());
    }

    #[test]
    fn test_parse_cpu_list_multiple() {
        let set = parse_cpu_list("0,2,4").unwrap();
        assert!(set.is_set(0).unwrap());
        assert!(!set.is_set(1).unwrap());
        assert!(set.is_set(2).unwrap());
        assert!(!set.is_set(3).unwrap());
        assert!(set.is_set(4).unwrap());
    }

    #[test]
    fn test_parse_cpu_list_range() {
        let set = parse_cpu_list("2-5").unwrap();
        assert!(!set.is_set(1).unwrap());
        for i in 2..=5 {
            assert!(set.is_set(i).unwrap());
        }
        assert!(!set.is_set(6).unwrap());
    }

    #[test]
    fn test_parse_cpu_list_stride() {
        let set = parse_cpu_list("1-10:2").unwrap();
        for cpu in [1usize, 3, 5, 7, 9] {
            assert!(set.is_set(cpu).unwrap(), "expected CPU {cpu} to be set");
        }
        for cpu in [0usize, 2, 4, 6, 8, 10] {
            assert!(
                !set.is_set(cpu).unwrap(),
                "expected CPU {cpu} to not be set"
            );
        }
    }

    #[test]
    fn test_parse_cpu_list_invalid_stride_zero() {
        assert!(parse_cpu_list("0-4:0").is_err());
    }

    #[test]
    fn test_parse_cpu_list_stride_without_range() {
        assert!(parse_cpu_list("0:2").is_err());
    }

    #[test]
    fn test_parse_cpu_list_plus_sign() {
        assert!(parse_cpu_list("+0").is_err());
        assert!(parse_cpu_list("0-+2").is_err());
        assert!(parse_cpu_list("0-4:+2").is_err());
    }

    #[test]
    fn test_parse_cpu_list_inverted_range() {
        assert!(parse_cpu_list("5-2").is_err());
    }

    #[test]
    fn test_format_hex_mask_basic() {
        let set = parse_hex_mask("3").unwrap();
        assert_eq!(format_hex_mask(&set), "3");
    }

    #[test]
    fn test_format_hex_mask_zero() {
        assert_eq!(format_hex_mask(&CpuSet::new()), "0");
    }

    #[test]
    fn test_format_hex_mask_round_trip() {
        for s in ["1", "3", "f", "ff", "deadbeef"] {
            let set = parse_hex_mask(s).unwrap();
            assert_eq!(format_hex_mask(&set), s, "round-trip failed for '{s}'");
        }
    }

    #[test]
    fn test_format_cpu_list_empty() {
        assert_eq!(format_cpu_list(&CpuSet::new()), "");
    }

    #[test]
    fn test_format_cpu_list_round_trip() {
        for s in ["0", "0-3", "0-2,5-7", "0-4:2", "1-9:2", "0-3,5-9:2"] {
            let set = parse_cpu_list(s).unwrap();
            assert_eq!(format_cpu_list(&set), s, "round-trip failed for '{s}'");
        }
    }

    #[test]
    fn test_format_cpu_list_stride_from_individual() {
        // Individual values that form a stride should produce stride notation
        let set = parse_cpu_list("0,2,4").unwrap();
        assert_eq!(format_cpu_list(&set), "0-4:2");

        let set = parse_cpu_list("1,3,5,7,9").unwrap();
        assert_eq!(format_cpu_list(&set), "1-9:2");
    }

    #[test]
    fn test_format_cpu_list_stride_too_short() {
        // A stride run of only 2 elements should not use stride notation
        let set = parse_cpu_list("0,2").unwrap();
        assert_eq!(format_cpu_list(&set), "0,2");
    }

    #[test]
    fn test_format_cpu_list_singleton_before_stride() {
        // A singleton followed by a stride run should not be consumed into
        // a 2-element consecutive range: [0,1,3,5] → "0,1-5:2" not "0-1,3,5"
        let set = parse_cpu_list("0,1-5:2").unwrap();
        assert_eq!(format_cpu_list(&set), "0,1-5:2");
    }

    #[test]
    fn test_read_task_pids() {
        let dir = tempfile::tempdir().unwrap();
        for tid in [100i32, 200, 300] {
            std::fs::create_dir(dir.path().join(tid.to_string())).unwrap();
        }
        let mut pids = read_task_pids(dir.path()).unwrap();
        pids.sort();
        assert_eq!(
            pids,
            vec![Pid::from_raw(100), Pid::from_raw(200), Pid::from_raw(300)]
        );
    }
}
