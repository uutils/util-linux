// This file is part of the uutils util-linux package.
//
// For the full copyright and license information, please view the LICENSE
// file that was distributed with this source code.

use clap::{builder::ValueParser, crate_version, value_parser, Arg, ArgAction, Command};
use uucore::{error::UResult, format_usage};

const ABOUT: &str = "Manage file locks from shell scripts.";
const USAGE: &str = "\
{} [options] <file>|<directory> <command> [<argument>...]
{} [options] <file>|<directory> -c <command>
{} [options] <file descriptor number>";

mod options {
    pub const SHARED: &str = "shared";
    pub const TIMEOUT: &str = "timeout";
    pub const EXCLUSIVE: &str = "exclusive";
    pub const UNLOCK: &str = "unlock";
    pub const NONBLOCK: &str = "nonblock";
    pub const CONFLICT_EXIT_CODE: &str = "conflict-exit-code";
    pub const COMMAND: &str = "command";

    // Positional arguments
    pub const FILE_OR_FD: &str = "file_or_fd";
    pub const PROG_ARGS: &str = "prog_args";
}

#[cfg(unix)]
mod errors;

#[cfg(unix)]
mod unix {
    use super::options;
    use crate::errors::{FlockError, EX_OSERR};
    use clap::ArgMatches;
    use std::{
        ffi::{OsStr, OsString},
        fs::{File, OpenOptions},
        os::fd::{AsRawFd, RawFd},
        os::unix::process::ExitStatusExt,
        process::Command as ProcessCommand,
        time::{Duration, Instant},
    };
    use uucore::error::{ExitCode, UResult};

    pub enum LockMode {
        Shared,
        Exclusive,
        Unlock,
    }

    impl LockMode {
        pub fn operation(&self) -> i32 {
            match self {
                Self::Shared => libc::LOCK_SH,
                Self::Exclusive => libc::LOCK_EX,
                Self::Unlock => libc::LOCK_UN,
            }
        }
    }

    pub fn lock_mode(matches: &ArgMatches) -> LockMode {
        if matches.get_flag(options::SHARED) {
            LockMode::Shared
        } else if matches.get_flag(options::UNLOCK) {
            LockMode::Unlock
        } else {
            LockMode::Exclusive
        }
    }

    pub fn deadline(timeout: Option<f64>) -> UResult<Option<Instant>> {
        timeout
            .map(|secs| {
                Duration::try_from_secs_f64(secs)
                    .ok()
                    .and_then(|d| Instant::now().checked_add(d))
                    .ok_or_else(|| FlockError::TimerSetup.into())
            })
            .transpose()
    }

    fn open_lock_file(path: &OsStr) -> UResult<File> {
        OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(path)
            .or_else(|err| OpenOptions::new().read(true).open(path).map_err(|_| err))
            .map_err(|source| {
                FlockError::OpenLockFile {
                    path: path.into(),
                    source,
                }
                .into()
            })
    }

    pub fn lock_target(file_or_fd: &OsStr, has_command: bool) -> UResult<(RawFd, Option<File>)> {
        if has_command {
            let file = open_lock_file(file_or_fd)?;
            let fd = file.as_raw_fd();
            Ok((fd, Some(file)))
        } else {
            let fd = file_or_fd
                .to_str()
                .and_then(|s| s.parse::<RawFd>().ok())
                .ok_or_else(|| FlockError::BadFileDescriptor {
                    file_or_fd: file_or_fd.into(),
                })?;
            Ok((fd, None))
        }
    }

    pub fn acquire_lock(
        fd: RawFd,
        operation: i32,
        nonblock: bool,
        deadline: Option<Instant>,
        conflict_exit_code: u8,
        file_or_fd: &OsStr,
    ) -> UResult<()> {
        loop {
            let op = if nonblock || deadline.is_some() {
                operation | libc::LOCK_NB
            } else {
                operation
            };

            // SAFETY: `fd` is either an open file descriptor from `open_lock_file` or a
            // user-supplied descriptor number (invalid descriptors fail cleanly with EBADF),
            // and `op` is a valid combination of `libc::LOCK_*` flags.
            if unsafe { libc::flock(fd, op) } == 0 {
                return Ok(());
            }

            let err = std::io::Error::last_os_error();
            match err.kind() {
                std::io::ErrorKind::WouldBlock => {
                    if nonblock {
                        return Err(ExitCode::new(i32::from(conflict_exit_code)));
                    }
                    if let Some(dl) = deadline {
                        let now = Instant::now();
                        if now >= dl {
                            return Err(ExitCode::new(i32::from(conflict_exit_code)));
                        }
                        std::thread::sleep((dl - now).min(Duration::from_millis(5)));
                        continue;
                    }
                }
                // EINTR: a signal interrupted the blocking call before the lock was acquired. This
                // is not an error, so retry.
                std::io::ErrorKind::Interrupted => continue,
                _ => {}
            }
            return Err(FlockError::CannotAcquireLock {
                file_or_fd: file_or_fd.into(),
                source: err,
            }
            .into());
        }
    }

    pub fn build_command(matches: &ArgMatches) -> Option<ProcessCommand> {
        if let Some(prog_args) = matches.get_many::<OsString>(options::PROG_ARGS) {
            let args: Vec<&OsString> = prog_args.collect();
            let mut command = ProcessCommand::new(args[0]);
            command.args(&args[1..]);
            Some(command)
        } else if let Some(shell_cmd) = matches.get_one::<OsString>(options::COMMAND) {
            let shell = std::env::var_os("SHELL")
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| OsString::from("/bin/sh"));
            let mut command = ProcessCommand::new(shell);
            command.arg("-c").arg(shell_cmd);
            Some(command)
        } else {
            None
        }
    }

    pub fn run_command(mut cmd: ProcessCommand) -> UResult<()> {
        match cmd.status() {
            Ok(status) => {
                let code = status
                    .code()
                    .or_else(|| status.signal().map(|sig| 128 + sig))
                    .unwrap_or(EX_OSERR);
                uucore::error::set_exit_code(code);
                Ok(())
            }
            Err(source) => Err(FlockError::FailedToExecute {
                program: cmd.get_program().into(),
                source,
            }
            .into()),
        }
    }
}

#[cfg(unix)]
#[uucore::main]
pub fn uumain(args: impl uucore::Args) -> UResult<()> {
    use std::ffi::OsString;
    use unix::*;

    let matches = uu_app().try_get_matches_from(args)?;
    let timeout: Option<f64> = matches.get_one::<f64>(options::TIMEOUT).copied();
    let nonblock = matches.get_flag(options::NONBLOCK);
    let conflict_exit_code = *matches.get_one::<u8>(options::CONFLICT_EXIT_CODE).unwrap();
    let has_command =
        matches.contains_id(options::PROG_ARGS) || matches.contains_id(options::COMMAND);
    let operation = lock_mode(&matches).operation();
    let file_or_fd = matches.get_one::<OsString>(options::FILE_OR_FD).unwrap();
    let (fd, _keep_open) = lock_target(file_or_fd, has_command)?;
    let deadline = deadline(timeout)?;

    acquire_lock(
        fd,
        operation,
        nonblock,
        deadline,
        conflict_exit_code,
        file_or_fd,
    )?;

    if let Some(cmd) = build_command(&matches) {
        run_command(cmd)?;
    }

    Ok(())
}

#[cfg(not(unix))]
#[uucore::main]
pub fn uumain(args: impl uucore::Args) -> UResult<()> {
    let _matches = uu_app().try_get_matches_from(args)?;
    Err(uucore::error::USimpleError::new(
        1,
        "`flock` is unavailable on this platform",
    ))
}

pub fn uu_app() -> Command {
    Command::new(uucore::util_name())
        .version(crate_version!())
        .about(ABOUT)
        .override_usage(format_usage(USAGE))
        .infer_long_args(true)
        .arg(
            Arg::new(options::SHARED)
                .short('s')
                .long("shared")
                .help("get a shared lock")
                .overrides_with_all([options::SHARED, options::EXCLUSIVE, options::UNLOCK])
                .action(ArgAction::SetTrue),
        )
        .arg(
            Arg::new(options::EXCLUSIVE)
                .short('x')
                .short_alias('e')
                .long("exclusive")
                .help("get an exclusive lock (default)")
                .overrides_with_all([options::SHARED, options::EXCLUSIVE, options::UNLOCK])
                .action(ArgAction::SetTrue),
        )
        .arg(
            Arg::new(options::UNLOCK)
                .short('u')
                .long("unlock")
                .help("remove a lock")
                .overrides_with_all([options::SHARED, options::EXCLUSIVE, options::UNLOCK])
                .action(ArgAction::SetTrue),
        )
        .arg(
            Arg::new(options::NONBLOCK)
                .short('n')
                .long("nonblocking")
                .visible_alias("nb")
                .alias("nonblock")
                .help("fail rather than wait")
                .action(ArgAction::SetTrue),
        )
        .arg(
            Arg::new(options::TIMEOUT)
                .short('w')
                .long("timeout")
                .alias("wait")
                .value_name("secs")
                .allow_negative_numbers(true)
                .help("wait for a limited amount of time")
                .value_parser(value_parser!(f64)),
        )
        .arg(
            Arg::new(options::CONFLICT_EXIT_CODE)
                .short('E')
                .long("conflict-exit-code")
                .value_name("number")
                .help("exit code after conflict or timeout")
                .default_value("1")
                .value_parser(value_parser!(u8)),
        )
        .arg(
            Arg::new(options::COMMAND)
                .short('c')
                .long("command")
                .value_name("command")
                .help("run a single command through the shell")
                .conflicts_with(options::PROG_ARGS)
                .value_parser(ValueParser::os_string()),
        )
        .arg(
            Arg::new(options::FILE_OR_FD)
                .index(1)
                .required(true)
                .help("file, directory, or file descriptor number")
                .value_parser(ValueParser::os_string()),
        )
        .arg(
            Arg::new(options::PROG_ARGS)
                .index(2)
                .num_args(1..)
                .trailing_var_arg(true)
                .help("command to execute and its arguments")
                .value_parser(ValueParser::os_string()),
        )
}
