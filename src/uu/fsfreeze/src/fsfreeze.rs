// This file is part of the uutils util-linux package.
//
// For the full copyright and license information, please view the LICENSE
// file that was distributed with this source code.

use clap::{crate_version, Arg, ArgAction, Command};
#[cfg(target_os = "linux")]
use std::{fs::File, io, os::fd::AsRawFd};
use uucore::{error::UResult, format_usage};
#[cfg(target_os = "linux")]
use uucore::{
    error::{strip_errno, USimpleError},
    libc,
};

const ABOUT: &str = "suspends or resumes modifications to a mounted filesystem";
const USAGE: &str = "{} <--freeze|--unfreeze> <MOUNTPOINT>";

#[cfg(target_os = "linux")]
#[uucore::main]
pub fn uumain(args: impl uucore::Args) -> UResult<()> {
    let matches: clap::ArgMatches = uu_app().try_get_matches_from(args)?;
    let (freeze, unfreeze) = (matches.get_flag("freeze"), matches.get_flag("unfreeze"));
    if freeze && unfreeze {
        return Err(USimpleError::new(
            1,
            "mutually exclusive arguments: --freeze --unfreeze",
        ));
    }
    if !freeze && !unfreeze {
        return Err(USimpleError::new(
            1,
            "neither --freeze or --unfreeze specified",
        ));
    }
    let mountpoints: Vec<&String> = matches
        .get_many::<String>("mountpoint")
        .map(|values| values.collect())
        .unwrap_or_default();
    let mountpoint = match mountpoints.as_slice() {
        [] => return Err(USimpleError::new(1, "no filename specified")),
        [mountpoint] => *mountpoint,
        _ => {
            return Err(USimpleError::new(
                1,
                format!(
                    "unexpected number of arguments\nTry '{} --help' for more information.",
                    uucore::util_name()
                ),
            ))
        }
    };
    let file = File::open(mountpoint).map_err(|e| {
        USimpleError::new(1, format!("cannot open {mountpoint}: {}", strip_errno(&e)))
    })?;
    let metadata = file.metadata().map_err(|e| {
        USimpleError::new(
            1,
            format!("stat of {mountpoint} failed: {}", strip_errno(&e)),
        )
    })?;
    if !metadata.is_dir() {
        return Err(USimpleError::new(
            1,
            format!("{mountpoint}: is not a directory"),
        ));
    }

    let (op_name, op_code) = if freeze {
        ("freeze", linux_raw_sys::ioctl::FIFREEZE)
    } else {
        ("unfreeze", linux_raw_sys::ioctl::FITHAW)
    };

    if unsafe { libc::ioctl(file.as_raw_fd(), op_code.into(), 0) } < 0 {
        return Err(USimpleError::new(
            1,
            format!(
                "{mountpoint}: {op_name} failed: {}",
                strip_errno(&io::Error::last_os_error())
            ),
        ));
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
