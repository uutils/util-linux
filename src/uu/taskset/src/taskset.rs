// This file is part of the uutils util-linux package.
//
// For the full copyright and license information, please view the LICENSE
// file that was distributed with this source code.

use clap::builder::ValueParser;
use clap::{Arg, ArgAction, Command, crate_version};
use uucore::error::UResult;
use uucore::format_usage;

const ABOUT: &str = "Show or change the CPU affinity of a process.";
const USAGE: &str = "{} [options] [mask | cpu-list] [pid|cmd [args...]]";

mod options {
    pub const ALL_TASKS: &str = "all-tasks";
    pub const PID: &str = "pid";
    pub const CPU_LIST: &str = "cpu-list";
    pub const ARGS: &str = "args";
}

#[cfg(target_os = "linux")]
mod linux {
    use std::ffi::{OsStr, OsString};
    use std::os::unix::process::CommandExt;
    use std::path::Path;
    use std::{fs, io, process};

    use clap::ArgMatches;
    use nix::errno::Errno;
    pub(super) use nix::sched::CpuSet;
    use nix::sched::{sched_getaffinity, sched_setaffinity};
    pub(super) use nix::unistd::Pid;
    use uucore::error::{UError, UIoError, UResult, USimpleError};

    use super::options;

    #[derive(Debug, thiserror::Error)]
    pub(super) enum TasksetError {
        #[error("failed to parse CPU mask: {0}")]
        InvalidCpuMask(String),
        #[error("failed to parse CPU list: {0}")]
        InvalidCpuList(String),
        #[error("CPU index out of range: {0}")]
        CpuIndexOutOfRange(usize),
        #[error("invalid PID argument: '{0}'")]
        InvalidPid(String),
        #[error("failed to get pid {pid}'s affinity: {}", err.desc())]
        GetAffinity { pid: Pid, err: Errno },
        #[error("failed to set pid {pid}'s affinity: {}", err.desc())]
        SetAffinity { pid: Pid, err: Errno },
        #[error("{0}")]
        Io(#[from] UIoError),
    }

    impl From<io::Error> for TasksetError {
        fn from(err: io::Error) -> Self {
            Self::Io(UIoError::from(err))
        }
    }

    impl UError for TasksetError {}

    pub(super) fn parse_pid(input: &str) -> Result<Pid, TasksetError> {
        let trimmed = input.trim_start_matches(|c| matches!(c, ' ' | '\t'..='\r'));
        let raw: i32 = trimmed
            .parse()
            .map_err(|_| TasksetError::InvalidPid(input.to_owned()))?;
        if raw == 0 {
            Ok(Pid::this())
        } else {
            Ok(Pid::from_raw(raw))
        }
    }

    fn parse_pid_arg(arg: &OsStr) -> Result<Pid, TasksetError> {
        let Some(s) = arg.to_str() else {
            return Err(TasksetError::InvalidPid(arg.to_string_lossy().into_owned()));
        };
        parse_pid(s)
    }

    pub(super) fn parse_hex_mask(input: &str) -> Result<CpuSet, TasksetError> {
        let stripped = input
            .strip_prefix("0x")
            .or_else(|| input.strip_prefix("0X"))
            .unwrap_or(input);

        if stripped
            .split(',')
            .any(|group| group.is_empty() || !group.bytes().all(|b| b.is_ascii_hexdigit()))
        {
            return Err(TasksetError::InvalidCpuMask(input.to_owned()));
        }

        let mut set = CpuSet::new();
        let mut bit_offset = 0usize;
        for ch in stripped.chars().rev().filter(|&c| c != ',') {
            let nibble = ch.to_digit(16).expect("validated ASCII hex digit");
            for bit in 0..4 {
                if (nibble & (1 << bit)) != 0 {
                    let cpu = bit_offset + bit;
                    set.set(cpu)
                        .map_err(|_| TasksetError::CpuIndexOutOfRange(cpu))?;
                }
            }
            bit_offset += 4;
        }
        Ok(set)
    }

    fn parse_cpu_index(s: &str) -> Option<usize> {
        if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        s.parse::<usize>().ok()
    }

    pub(super) fn parse_cpu_list(input: &str) -> Result<CpuSet, TasksetError> {
        let invalid = || TasksetError::InvalidCpuList(input.to_owned());
        let mut set = CpuSet::new();

        for part in input.split(',') {
            let (start, end, stride) = if let Some((start_str, rest)) = part.split_once('-') {
                let (end_str, stride) = if let Some((end_str, stride_str)) = rest.split_once(':') {
                    let stride = parse_cpu_index(stride_str).ok_or_else(invalid)?;
                    if stride == 0 {
                        return Err(invalid());
                    }
                    (end_str, stride)
                } else {
                    (rest, 1)
                };
                let start = parse_cpu_index(start_str).ok_or_else(invalid)?;
                let end = parse_cpu_index(end_str).ok_or_else(invalid)?;
                if start > end {
                    return Err(invalid());
                }
                (start, end, stride)
            } else {
                let cpu = parse_cpu_index(part).ok_or_else(invalid)?;
                (cpu, cpu, 1)
            };

            for cpu in (start..=end).step_by(stride) {
                set.set(cpu)
                    .map_err(|_| TasksetError::CpuIndexOutOfRange(cpu))?;
            }
        }

        Ok(set)
    }

    fn parse_mask_arg(arg: &OsStr, cpu_list: bool) -> Result<CpuSet, TasksetError> {
        let Some(s) = arg.to_str() else {
            let lossy = arg.to_string_lossy().into_owned();
            return Err(if cpu_list {
                TasksetError::InvalidCpuList(lossy)
            } else {
                TasksetError::InvalidCpuMask(lossy)
            });
        };
        if cpu_list {
            parse_cpu_list(s)
        } else {
            parse_hex_mask(s)
        }
    }

    pub(super) fn format_hex_mask(set: &CpuSet) -> String {
        let mut out = String::new();
        let num_nibbles = CpuSet::count().div_ceil(4);
        for nibble_idx in (0..num_nibbles).rev() {
            let base = nibble_idx * 4;
            let mut nibble = 0u32;
            for bit in 0..4 {
                let cpu = base + bit;
                if cpu < CpuSet::count() && set.is_set(cpu).unwrap_or(false) {
                    nibble |= 1 << bit;
                }
            }
            if nibble != 0 || !out.is_empty() {
                out.push(char::from_digit(nibble, 16).expect("nibble is in 0..16"));
            }
        }
        if out.is_empty() {
            out.push('0');
        }
        out
    }

    pub(super) fn format_cpu_list(set: &CpuSet) -> String {
        let cpus: Vec<usize> = (0..CpuSet::count())
            .filter(|&cpu| set.is_set(cpu).unwrap_or(false))
            .collect();

        let mut parts = Vec::new();
        let mut i = 0;
        while i < cpus.len() {
            if i + 2 < cpus.len() {
                let stride = cpus[i + 1] - cpus[i];
                let mut end = i + 1;
                while end + 1 < cpus.len() && cpus[end + 1] - cpus[end] == stride {
                    end += 1;
                }
                // Like util-linux, only collapse runs of 3+ CPUs so a 2-element
                // pair does not consume the start of a following stride run.
                if end - i >= 2 {
                    if stride == 1 {
                        parts.push(format!("{}-{}", cpus[i], cpus[end]));
                    } else {
                        parts.push(format!("{}-{}:{stride}", cpus[i], cpus[end]));
                    }
                    i = end + 1;
                    continue;
                }
            }
            parts.push(cpus[i].to_string());
            i += 1;
        }

        parts.join(",")
    }

    pub(super) fn read_task_pids(task_dir: impl AsRef<Path>) -> Result<Vec<Pid>, TasksetError> {
        let mut pids = Vec::new();
        for entry in fs::read_dir(task_dir)? {
            let entry = entry?;
            if let Some(name) = entry.file_name().to_str()
                && let Ok(tid) = name.parse::<i32>()
            {
                pids.push(Pid::from_raw(tid));
            }
        }
        Ok(pids)
    }

    fn print_affinity(pid: Pid, label: &str, set: &CpuSet, cpu_list: bool) {
        let (kind, value) = if cpu_list {
            ("list", format_cpu_list(set))
        } else {
            ("mask", format_hex_mask(set))
        };
        println!("pid {pid}'s {label} affinity {kind}: {value}");
    }

    fn process_task(
        pid: Pid,
        new_mask: Option<&CpuSet>,
        cpu_list: bool,
        ignore_esrch: bool,
    ) -> Result<(), TasksetError> {
        let current = match sched_getaffinity(pid) {
            Ok(set) => set,
            Err(Errno::ESRCH) if ignore_esrch => return Ok(()),
            Err(err) => return Err(TasksetError::GetAffinity { pid, err }),
        };
        print_affinity(pid, "current", &current, cpu_list);

        if let Some(mask) = new_mask {
            match sched_setaffinity(pid, mask) {
                Ok(()) => {}
                Err(Errno::ESRCH) if ignore_esrch => return Ok(()),
                Err(err) => return Err(TasksetError::SetAffinity { pid, err }),
            }
            // Re-read from the kernel so the printed value reflects clamping.
            let updated = match sched_getaffinity(pid) {
                Ok(set) => set,
                Err(Errno::ESRCH) if ignore_esrch => return Ok(()),
                Err(err) => return Err(TasksetError::GetAffinity { pid, err }),
            };
            print_affinity(pid, "new", &updated, cpu_list);
        }

        Ok(())
    }

    pub(super) fn run(matches: &ArgMatches) -> UResult<()> {
        let pid_mode = matches.get_flag(options::PID);
        let cpu_list = matches.get_flag(options::CPU_LIST);
        let all_tasks = matches.get_flag(options::ALL_TASKS);
        let positional: Vec<&OsStr> = matches
            .get_many::<OsString>(options::ARGS)
            .into_iter()
            .flatten()
            .map(OsString::as_os_str)
            .collect();

        if pid_mode {
            let (new_mask, pid) = match positional.as_slice() {
                [] => return Err(USimpleError::new(1, "missing argument: PID")),
                [pid_arg] => (None, parse_pid_arg(pid_arg)?),
                [mask_arg, pid_arg] => (
                    Some(parse_mask_arg(mask_arg, cpu_list)?),
                    parse_pid_arg(pid_arg)?,
                ),
                _ => return Err(USimpleError::new(1, "too many arguments")),
            };

            if all_tasks {
                for tid in read_task_pids(format!("/proc/{pid}/task"))? {
                    // Threads may exit concurrently while iterating /proc/<pid>/task.
                    process_task(tid, new_mask.as_ref(), cpu_list, true)?;
                }
            } else {
                process_task(pid, new_mask.as_ref(), cpu_list, false)?;
            }
            return Ok(());
        }

        let [mask_arg, cmd, cmd_args @ ..] = positional.as_slice() else {
            return Err(USimpleError::new(1, "mask/list and command required"));
        };

        let mask = parse_mask_arg(mask_arg, cpu_list)?;
        sched_setaffinity(Pid::from_raw(0), &mask).map_err(|err| TasksetError::SetAffinity {
            pid: Pid::this(),
            err,
        })?;

        let err = process::Command::new(cmd).args(cmd_args).exec();
        let code = if err.kind() == io::ErrorKind::NotFound {
            127
        } else {
            126
        };
        Err(USimpleError::new(
            code,
            format!(
                "failed to execute {}: {}",
                cmd.to_string_lossy(),
                UIoError::from(err)
            ),
        ))
    }
}

#[cfg(all(test, target_os = "linux"))]
use linux::*;

#[cfg(target_os = "linux")]
#[uucore::main]
pub fn uumain(args: impl uucore::Args) -> UResult<()> {
    let matches = uu_app().try_get_matches_from(args)?;
    linux::run(&matches)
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

pub fn uu_app() -> Command {
    Command::new(uucore::util_name())
        .version(crate_version!())
        .about(ABOUT)
        .override_usage(format_usage(USAGE))
        .infer_long_args(true)
        .arg(
            Arg::new(options::ALL_TASKS)
                .short('a')
                .long(options::ALL_TASKS)
                .action(ArgAction::SetTrue)
                .help("operate on all the tasks (threads) for a given pid"),
        )
        .arg(
            Arg::new(options::PID)
                .short('p')
                .long(options::PID)
                .action(ArgAction::SetTrue)
                .help("operate on existing given pid"),
        )
        .arg(
            Arg::new(options::CPU_LIST)
                .short('c')
                .long(options::CPU_LIST)
                .action(ArgAction::SetTrue)
                .help("display and specify cpus in list format"),
        )
        .arg(
            Arg::new(options::ARGS)
                .num_args(0..)
                .trailing_var_arg(true)
                .value_parser(ValueParser::os_string()),
        )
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
        assert_eq!(parse_pid(" 123").unwrap(), Pid::from_raw(123));
        assert_eq!(parse_pid("\t\x0b123").unwrap(), Pid::from_raw(123));
        assert!(parse_pid("123 ").is_err());
        assert!(parse_pid("   ").is_err());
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
