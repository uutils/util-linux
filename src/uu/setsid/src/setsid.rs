// This file is part of the uutils util-linux package.
//
// For the full copyright and license information, please view the LICENSE
// file that was distributed with this source code.

use clap::builder::ValueParser;
use clap::{crate_version, Command};
use clap::{Arg, ArgAction};
use uucore::{error::UResult, format_usage};

const ABOUT: &str = "Run a program in a new session.";
const USAGE: &str = "{} [options] <program> [argument ...]";

#[cfg(target_family = "unix")]
mod unix {
    pub use std::ffi::{OsStr, OsString};
    pub use std::os::unix::process::{CommandExt, ExitStatusExt};
    pub use std::{io, process};
    pub use uucore::error::{FromIo, UIoError, UResult};

    // The promise made by setsid(1) is that it forks if the process
    // is already a group leader, not session leader.
    pub fn already_group_leader() -> bool {
        let leader = unsafe { libc::getpgrp() };
        leader == process::id() as i32
    }

    pub fn report_failure_to_exec(error: io::Error, executable: &OsStr, set_error: bool) {
        let kind = error.kind();

        uucore::show_error!(
            "failed to execute {}: {}",
            executable.to_string_lossy(),
            UIoError::from(error)
        );

        if set_error {
            // Match util-linux' errexec(): a missing program is reported as
            // 127, every other exec failure as 126.
            uucore::error::set_exit_code(if kind == io::ErrorKind::NotFound {
                127
            } else {
                126
            });
        }
    }

    #[derive(Debug)]
    pub enum PrepareError {
        Setsid(io::Error),
        ControllingTty(io::Error),
    }

    impl PrepareError {
        pub fn report(self) {
            let (context, error) = match self {
                Self::Setsid(error) => ("failed to create a new session", error),
                Self::ControllingTty(error) => ("failed to set the controlling terminal", error),
            };

            uucore::show_error!("{context}: {}", UIoError::from(error));
        }
    }

    // This function will be potentially called after a fork(), so what it can do
    // is quite restricted. This is the meat of the program.
    pub fn prepare_child(take_controlling_tty: bool) -> Result<(), PrepareError> {
        // SAFETY: this is effectively a wrapper to the setsid syscall.
        let pid = unsafe { libc::setsid() };

        // We fork if we are already a group leader, so an error here should
        // be impossible. Return it anyway: this runs in the child after
        // fork(), where panicking is not safe.
        if pid < 0 {
            return Err(PrepareError::Setsid(io::Error::last_os_error()));
        }
        debug_assert_eq!(pid, process::id() as i32);

        // On some platforms (i.e. aarch64 Linux) TIOCSCTTY is the same type as the second argument,
        // but on some it is u64, while the expected type is u32.
        // SAFETY: the ioctl should not make any changes to memory, basically a wrapper
        // to the syscall.
        #[allow(clippy::useless_conversion)]
        if take_controlling_tty && unsafe { libc::ioctl(0, libc::TIOCSCTTY.into(), 1) } < 0 {
            return Err(PrepareError::ControllingTty(io::Error::last_os_error()));
        }
        Ok(())
    }

    pub fn spawn_command(
        mut to_run: process::Command,
        executable: &OsStr,
        wait_child: bool,
    ) -> UResult<()> {
        let mut child = match to_run.spawn() {
            Ok(child) => child,
            Err(error) => {
                report_failure_to_exec(error, executable, wait_child);
                return Ok(());
            }
        };

        if !wait_child {
            return Ok(());
        }

        match child.wait() {
            Ok(status) => {
                let exit_code = match (status.code(), status.signal()) {
                    (Some(code), _) => code,
                    (None, Some(signal)) => {
                        uucore::show_error!("child {} did not exit normally", child.id());
                        128 + signal
                    }
                    (None, None) => {
                        return Err(uucore::error::USimpleError::new(
                            1,
                            format!(
                                "child {} exited with an unknown status: {status:?}",
                                child.id()
                            ),
                        ));
                    }
                };
                uucore::error::set_exit_code(exit_code);
                Ok(())
            }
            Err(error) => {
                Err(error.map_err_context(|| format!("failed to wait on PID {}", child.id())))
            }
        }
    }
}

#[cfg(target_family = "unix")]
use unix::*;

#[cfg(target_family = "unix")]
#[uucore::main]
pub fn uumain(args: impl uucore::Args) -> UResult<()> {
    let matches: clap::ArgMatches = uu_app().try_get_matches_from(args)?;

    let force_fork = matches.get_flag("fork");
    let wait_child = matches.get_flag("wait");
    let take_controlling_tty = matches.get_flag("ctty");

    let command: Vec<_> = match matches.get_many::<OsString>("command") {
        Some(v) => v.collect(),
        None => return Err(uucore::error::USimpleError::new(1, "no command specified")),
    };

    // We know we have at least one item, as none was
    // handled as an error on the match above.
    let executable = command[0];
    let arguments = command.get(1..).unwrap_or(&[]);

    let mut to_run = process::Command::new(executable);
    to_run.args(arguments.iter());

    // SAFETY: pre_exec() happens post-fork, so the process can potentially
    // be in a broken state. Do not return errors through pre_exec(): std
    // reports them as exec failures and loses the failure context. Report
    // the specific error and exit directly instead.
    unsafe {
        to_run.pre_exec(move || match prepare_child(take_controlling_tty) {
            Ok(()) => Ok(()),
            Err(error) => {
                error.report();
                // SAFETY: this is safer than process::exit(), which may
                // allocate and is not safe post-fork.
                libc::_exit(1)
            }
        });
    };

    if force_fork || already_group_leader() {
        spawn_command(to_run, executable, wait_child)?;
    } else {
        let error = to_run.exec();
        report_failure_to_exec(error, executable, true);
    }

    Ok(())
}

#[cfg(not(target_family = "unix"))]
#[uucore::main]
pub fn uumain(args: impl uucore::Args) -> UResult<()> {
    let _matches: clap::ArgMatches = uu_app().try_get_matches_from(args)?;

    Err(uucore::error::USimpleError::new(
        1,
        "`setsid` is unavailable on non-UNIX-like platforms.",
    ))
}

pub fn uu_app() -> Command {
    Command::new(uucore::util_name())
        .version(crate_version!())
        .about(ABOUT)
        .override_usage(format_usage(USAGE))
        .infer_long_args(true)
        .arg(
            Arg::new("ctty")
                .short('c')
                .long("ctty")
                .action(ArgAction::SetTrue)
                .value_parser(ValueParser::bool())
                .help("Take the current controlling terminal"),
        )
        .arg(
            Arg::new("fork")
                .short('f')
                .long("fork")
                .action(ArgAction::SetTrue)
                .value_parser(ValueParser::bool())
                .long_help("Always create a new process. By default this is only done if we are already a process group lead."),
        )
        .arg(
            Arg::new("wait")
                .short('w')
                .long("wait")
                .action(ArgAction::SetTrue)
                .value_parser(ValueParser::bool())
                .help("Wait for the command to finish and exit with its exit code."),
        )
        .arg(
            Arg::new("command")
                .help("Program to be executed, followed by its arguments")
                .index(1)
                .action(ArgAction::Set)
                .trailing_var_arg(true)
                .value_parser(ValueParser::os_string())
                .num_args(1..),
        )
}

#[cfg(all(test, target_family = "unix"))]
mod tests {
    use super::unix::{prepare_child, PrepareError};
    use std::env;
    use std::process::{self, Command};

    const CHILD_ENV: &str = "UU_SETSID_TEST_SETSID_FAILURE";
    const TEST_NAME: &str = "tests::prepare_child_reports_setsid_failure";

    // Calling setsid(2) from a process group leader fails with EPERM. The
    // function runs in the child after fork(), so it must return an error
    // instead of panicking/asserting.
    #[test]
    fn prepare_child_reports_setsid_failure() {
        if env::var_os(CHILD_ENV).is_some() {
            // Spawned by the parent branch below, so it is safe to change our
            // own process group. Making ourselves a group leader forces
            // setsid(2) to fail.
            unsafe { libc::setpgid(0, 0) };
            if unsafe { libc::getpgrp() } != process::id() as i32 {
                process::exit(2);
            }

            match prepare_child(false) {
                Ok(()) => process::exit(3),
                Err(PrepareError::Setsid(error)) if error.raw_os_error() == Some(libc::EPERM) => {
                    process::exit(0)
                }
                Err(_) => process::exit(4),
            }
        }

        // Run the child scenario in a fresh process: the test harness is
        // multithreaded and forking it here would not be safe.
        let status = Command::new(env::current_exe().unwrap())
            .args(["--exact", TEST_NAME, "--nocapture"])
            .env(CHILD_ENV, "1")
            .status()
            .expect("failed to spawn the test binary");

        assert!(
            status.success(),
            "prepare_child should report a setsid failure as an error, not panic (child status: {status})"
        );
    }
}
