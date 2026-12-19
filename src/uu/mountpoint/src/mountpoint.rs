// This file is part of the uutils util-linux package.
//
// For the full copyright and license information, please view the LICENSE
// file that was distributed with this source code.

use clap::{crate_version, Command};
use clap::{Arg, ArgAction};
use std::env;
#[cfg(not(windows))]
use std::fs;
#[cfg(not(windows))]
use std::os::unix::fs::MetadataExt;
use std::process;
use uucore::error::{set_exit_code, strip_errno, UResult, USimpleError};
use uucore::format_usage;

const ABOUT: &str = "See if a directory or file is a mountpoint";
const USAGE: &str = "\
{} [-d|-q] directory|file
{}
{} -x device";

#[uucore::main]
pub fn uumain(args: impl uucore::Args) -> UResult<()> {
    let matches: clap::ArgMatches = uu_app().try_get_matches_from(args)?;
    let path = matches.get_one::<String>("path");
    let quiet = matches.get_flag("quiet");
    let nofollow = matches.get_flag("nofollow");

    if let Some(path) = path {
        match check_path(path, nofollow) {
            Ok(true) => {
                if !quiet {
                    println!("{path} is a mountpoint");
                }
            }
            Ok(false) => {
                if !quiet {
                    println!("{path} is not a mountpoint");
                }
                set_exit_code(32);
            }
            // --quiet keeps the exit status but drops the message
            Err(_) if quiet => set_exit_code(1),
            Err(e) => return Err(USimpleError::new(1, format!("{path}: {}", strip_errno(&e)))),
        }
    } else {
        // Handle the case where path is not provided
        eprintln!("Error: Path argument is required");
        process::exit(1);
    }
    Ok(())
}

/// With --nofollow a symbolic link is judged as the link itself, which is never a
/// mount point, instead of what it points to.
#[cfg(not(windows))]
fn check_path(path: &str, nofollow: bool) -> std::io::Result<bool> {
    if nofollow && fs::symlink_metadata(path)?.file_type().is_symlink() {
        return Ok(false);
    }
    is_mountpoint(path)
}

#[cfg(windows)]
fn check_path(path: &str, _nofollow: bool) -> std::io::Result<bool> {
    is_mountpoint(path)
}

/// A path is a mount point when the kernel lists it in mountinfo, which also
/// covers bind mounts on the same device and mounts on files. Without /proc
/// (a chroot, early boot) it falls back to comparing with the parent.
#[cfg(target_os = "linux")]
fn is_mountpoint(path: &str) -> std::io::Result<bool> {
    use std::os::unix::ffi::OsStrExt;

    let target = fs::canonicalize(path)?;
    let Ok(mountinfo) = fs::read("/proc/self/mountinfo") else {
        return is_mountpoint_by_device(path);
    };
    Ok(mountinfo
        .split(|&b| b == b'\n')
        .filter_map(|line| line.split(|&b| b == b' ').nth(4))
        .any(|mount_point| unescape_mountinfo(mount_point) == target.as_os_str().as_bytes()))
}

/// mountinfo writes space, tab, newline and backslash as `\ooo` octal escapes.
#[cfg(target_os = "linux")]
fn unescape_mountinfo(field: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(field.len());
    let mut i = 0;
    while i < field.len() {
        let octal = field
            .get(i + 1..i + 4)
            .filter(|d| d.iter().all(|c| (b'0'..=b'7').contains(c)));
        match (field[i], octal) {
            (b'\\', Some(d)) => {
                out.push((d[0] - b'0') * 64 + (d[1] - b'0') * 8 + (d[2] - b'0'));
                i += 4;
            }
            (c, _) => {
                out.push(c);
                i += 1;
            }
        }
    }
    out
}

#[cfg(all(not(windows), not(target_os = "linux")))]
fn is_mountpoint(path: &str) -> std::io::Result<bool> {
    is_mountpoint_by_device(path)
}

#[cfg(not(windows))]
fn is_mountpoint_by_device(path: &str) -> std::io::Result<bool> {
    let metadata = fs::metadata(path)?;
    if !metadata.is_dir() {
        return Ok(false);
    }

    // A mount point sits on another device than its parent; `/` is its own parent
    let parent = fs::metadata(std::path::Path::new(path).join(".."))?;
    Ok(parent.dev() != metadata.dev() || parent.ino() == metadata.ino())
}

// TODO: implement for windows
#[cfg(windows)]
fn is_mountpoint(_path: &str) -> std::io::Result<bool> {
    Ok(false)
}

pub fn uu_app() -> Command {
    Command::new(uucore::util_name())
        .version(crate_version!())
        .about(ABOUT)
        .override_usage(format_usage(USAGE))
        .infer_long_args(true)
        .arg(
            Arg::new("quiet")
                .short('q')
                .long("quiet")
                .action(ArgAction::SetTrue)
                .help("Be quiet, only set the exit status"),
        )
        .arg(
            Arg::new("nofollow")
                .long("nofollow")
                .action(ArgAction::SetTrue)
                .help("Do not follow symlink"),
        )
        .arg(
            Arg::new("path")
                .value_name("PATH")
                .help("Path to check for mountpoint")
                .required(true)
                .index(1),
        )
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::unescape_mountinfo;

    #[test]
    fn test_unescape_mountinfo() {
        assert_eq!(unescape_mountinfo(br"/mnt/a\040b"), b"/mnt/a b");
        assert_eq!(unescape_mountinfo(br"/mnt/a\134b"), br"/mnt/a\b");
        assert_eq!(unescape_mountinfo(br"/mnt/a\"), br"/mnt/a\");
        assert_eq!(unescape_mountinfo(br"/mnt/a\04"), br"/mnt/a\04");
        assert_eq!(unescape_mountinfo(br"/mnt/a\9b"), br"/mnt/a\9b");
    }
}
