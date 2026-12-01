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
{} -x device";

#[uucore::main]
pub fn uumain(args: impl uucore::Args) -> UResult<()> {
    let matches: clap::ArgMatches = uu_app().try_get_matches_from(args)?;
    let path = matches.get_one::<String>("path");
    let quiet = matches.get_flag("quiet");

    if let Some(path) = path {
        if matches.get_flag("devno") {
            return print_block_devno(path, quiet);
        }
        if matches.get_flag("fs-devno") {
            match fs_devno(path) {
                Ok(Some(devno)) => println!("{devno}"),
                Ok(None) => {
                    if !quiet {
                        println!("{path} is not a mountpoint");
                    }
                    set_exit_code(32);
                }
                Err(_) if quiet => set_exit_code(1),
                Err(e) => return Err(USimpleError::new(1, format!("{path}: {}", strip_errno(&e)))),
            }
            return Ok(());
        }
        match is_mountpoint(path) {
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

/// The `major:minor` of the filesystem mounted on `path`, or `None` when it is
/// not a mount point. Like util-linux, this is the device number of the
/// topmost (last) mountinfo entry for the path, which can differ from the
/// path's `st_dev`, for example for a bind-mounted file.
#[cfg(target_os = "linux")]
fn fs_devno(path: &str) -> std::io::Result<Option<String>> {
    use std::os::unix::ffi::OsStrExt;

    let target = fs::canonicalize(path)?;
    let Ok(mountinfo) = fs::read("/proc/self/mountinfo") else {
        return fs_devno_by_device(path);
    };
    // the last entry for a mount point is the topmost mount
    Ok(mountinfo.rsplit(|&b| b == b'\n').find_map(|line| {
        let mut fields = line.split(|&b| b == b' ');
        let devno = fields.nth(2)?;
        let mount_point = fields.nth(1)?;
        (unescape_mountinfo(mount_point) == target.as_os_str().as_bytes())
            .then(|| String::from_utf8_lossy(devno).into_owned())
    }))
}

#[cfg(all(not(windows), not(target_os = "linux")))]
fn fs_devno(path: &str) -> std::io::Result<Option<String>> {
    fs_devno_by_device(path)
}

#[cfg(not(windows))]
fn fs_devno_by_device(path: &str) -> std::io::Result<Option<String>> {
    if !is_mountpoint_by_device(path)? {
        return Ok(None);
    }
    Ok(Some(format_devno(fs::metadata(path)?.dev())))
}

#[cfg(windows)]
fn fs_devno(_path: &str) -> std::io::Result<Option<String>> {
    Ok(None)
}

#[cfg(not(windows))]
fn format_devno(dev: u64) -> String {
    // dev_t is narrower than u64 on some platforms, such as macOS
    #[allow(clippy::unnecessary_cast)]
    let dev = dev as libc::dev_t;
    format!("{}:{}", libc::major(dev), libc::minor(dev))
}

/// Prints the `major:minor` of the block device `path`.
#[cfg(not(windows))]
fn print_block_devno(path: &str, quiet: bool) -> UResult<()> {
    use std::os::unix::fs::FileTypeExt;

    let metadata = match fs::metadata(path) {
        Ok(metadata) => metadata,
        Err(_) if quiet => {
            set_exit_code(1);
            return Ok(());
        }
        Err(e) => return Err(USimpleError::new(1, format!("{path}: {}", strip_errno(&e)))),
    };
    if metadata.file_type().is_block_device() {
        println!("{}", format_devno(metadata.rdev()));
    } else {
        if !quiet {
            uucore::show_error!("{path}: not a block device");
        }
        set_exit_code(32);
    }
    Ok(())
}

#[cfg(windows)]
fn print_block_devno(path: &str) -> UResult<()> {
    uucore::show_error!("{path}: not a block device");
    set_exit_code(32);
    Ok(())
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
            Arg::new("fs-devno")
                .short('d')
                .long("fs-devno")
                .action(ArgAction::SetTrue)
                .help("Print the major/minor device number of the filesystem mounted on PATH"),
        )
        .arg(
            Arg::new("devno")
                .short('x')
                .long("devno")
                .action(ArgAction::SetTrue)
                .help("Print the major/minor device number of the block device PATH"),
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
