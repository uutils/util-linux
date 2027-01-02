// This file is part of the uutils util-linux package.
//
// For the full copyright and license information, please view the LICENSE
// file that was distributed with this source code.

use clap::{crate_version, Arg, ArgAction, Command};
#[cfg(target_os = "linux")]
use std::{fs::File, io, os::fd::AsRawFd};
#[cfg(target_os = "linux")]
use thiserror::Error;
use uucore::{error::UResult, format_usage};
#[cfg(target_os = "linux")]
use uucore::{
    error::{strip_errno, UError},
    libc,
};

const ABOUT: &str = "suspends or resumes modifications to a mounted filesystem";
const USAGE: &str = "{} <--freeze|--unfreeze> <MOUNTPOINT>";

#[cfg(target_os = "linux")]
#[derive(Debug, Error)]
enum FsfreezeError {
    #[error("mutually exclusive arguments: --freeze --unfreeze")]
    MutuallyExclusive,
    #[error("neither --freeze or --unfreeze specified")]
    NoOperation,
    #[error("no filename specified")]
    NoFilename,
    #[error("unexpected number of arguments")]
    UnexpectedArguments,
    #[error("cannot open {path}: {}", strip_errno(.source))]
    Open { path: String, source: io::Error },
    #[error("stat of {path} failed: {}", strip_errno(.source))]
    Stat { path: String, source: io::Error },
    #[error("{0}: is not a directory")]
    NotADirectory(String),
    #[error("{path}: {operation} failed: {}", strip_errno(.source))]
    Ioctl {
        path: String,
        operation: &'static str,
        source: io::Error,
    },
}

#[cfg(target_os = "linux")]
impl UError for FsfreezeError {
    fn usage(&self) -> bool {
        matches!(self, Self::UnexpectedArguments)
    }
}

#[cfg(target_os = "linux")]
#[uucore::main]
pub fn uumain(args: impl uucore::Args) -> UResult<()> {
    let matches: clap::ArgMatches = uu_app().try_get_matches_from(args)?;
    let (freeze, unfreeze) = (matches.get_flag("freeze"), matches.get_flag("unfreeze"));
    if freeze && unfreeze {
        return Err(FsfreezeError::MutuallyExclusive.into());
    }
    if !freeze && !unfreeze {
        return Err(FsfreezeError::NoOperation.into());
    }
    let mountpoints: Vec<&String> = matches
        .get_many::<String>("mountpoint")
        .map(|values| values.collect())
        .unwrap_or_default();
    let mountpoint = match mountpoints.as_slice() {
        [] => return Err(FsfreezeError::NoFilename.into()),
        [mountpoint] => *mountpoint,
        _ => return Err(FsfreezeError::UnexpectedArguments.into()),
    };
    let file = File::open(mountpoint).map_err(|source| FsfreezeError::Open {
        path: mountpoint.clone(),
        source,
    })?;
    let metadata = file.metadata().map_err(|source| FsfreezeError::Stat {
        path: mountpoint.clone(),
        source,
    })?;
    if !metadata.is_dir() {
        return Err(FsfreezeError::NotADirectory(mountpoint.clone()).into());
    }

    let (operation, op_code) = if freeze {
        ("freeze", linux_raw_sys::ioctl::FIFREEZE)
    } else {
        ("unfreeze", linux_raw_sys::ioctl::FITHAW)
    };

    // SAFETY: `file` keeps the descriptor open during the call, and FIFREEZE and
    // FITHAW ignore their integer argument, so no memory is read or written.
    if unsafe { libc::ioctl(file.as_raw_fd(), op_code.into(), 0) } < 0 {
        return Err(FsfreezeError::Ioctl {
            path: mountpoint.clone(),
            operation,
            source: io::Error::last_os_error(),
        }
        .into());
    }
    Ok(())
}

pub fn uu_app() -> Command {
    Command::new(uucore::util_name())
        .version(crate_version!())
        .about(ABOUT)
        .override_usage(format_usage(USAGE))
        .infer_long_args(true)
        .arg(
            Arg::new("freeze")
                .short('f')
                .long("freeze")
                .help("freeze the filesystem")
                .action(ArgAction::SetTrue)
                .overrides_with("freeze"),
        )
        .arg(
            Arg::new("unfreeze")
                .short('u')
                .long("unfreeze")
                .help("unfreeze the filesystem")
                .action(ArgAction::SetTrue)
                .overrides_with("unfreeze"),
        )
        .arg(
            Arg::new("mountpoint")
                .help("mountpoint of the filesystem")
                .hide(true)
                .num_args(0..)
                .action(ArgAction::Append),
        )
}

#[cfg(not(target_os = "linux"))]
#[uucore::main]
pub fn uumain(args: impl uucore::Args) -> UResult<()> {
    let _matches: clap::ArgMatches = uu_app().try_get_matches_from(args)?;

    Err(uucore::error::USimpleError::new(
        1,
        "`fsfreeze` is available only on Linux.",
    ))
}
