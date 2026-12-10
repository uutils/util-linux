// This file is part of the uutils util-linux package.
//
// For the full copyright and license information, please view the LICENSE
// file that was distributed with this source code.

use clap::{crate_version, Arg, Command};
use uucore::error::{set_exit_code, UResult, USimpleError};
use uucore::{format_usage, help_about, help_usage};

const ABOUT: &str = help_about!("renice.md");
const USAGE: &str = help_usage!("renice.md");

#[derive(Clone, Copy, PartialEq)]
enum Who {
    Process,
    Group,
    User,
}

impl Who {
    fn name(self) -> &'static str {
        match self {
            Self::Process => "process ID",
            Self::Group => "process group ID",
            Self::User => "user ID",
        }
    }
}

/// Parse a number like strtol(): blanks and a sign are accepted before the
/// digits and the whole string must be consumed. An empty string is 0.
/// Values out of the i64 range saturate.
fn parse_long(arg: &str) -> Option<i64> {
    if arg.is_empty() {
        return Some(0);
    }
    let trimmed = arg.trim_start_matches(|c| matches!(c, ' ' | '\t'..='\r'));
    let (negative, digits) = match trimmed.as_bytes().first() {
        Some(b'-') => (true, &trimmed[1..]),
        Some(b'+') => (false, &trimmed[1..]),
        _ => (false, trimmed),
    };
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let value = digits.parse::<i128>().unwrap_or(i128::MAX);
    let value = if negative { -value } else { value };
    Some(value.clamp(i64::MIN.into(), i64::MAX.into()) as i64)
}

#[cfg(unix)]
fn errno_location() -> *mut libc::c_int {
    #[cfg(any(target_os = "linux", target_os = "android", target_os = "emscripten"))]
    unsafe {
        libc::__errno_location()
    }
    #[cfg(any(target_os = "macos", target_os = "ios", target_os = "freebsd"))]
    unsafe {
        libc::__error()
    }
    #[cfg(any(target_os = "openbsd", target_os = "netbsd"))]
    unsafe {
        libc::__errno()
    }
}

#[cfg(unix)]
fn get_priority(who: Who, id: u32) -> Result<i32, std::io::Error> {
    let which = match who {
        Who::Process => libc::PRIO_PROCESS,
        Who::Group => libc::PRIO_PGRP,
        Who::User => libc::PRIO_USER,
    };
    // -1 is a valid priority, so errno is the only way to tell an error
    unsafe {
        *errno_location() = 0;
        let priority = libc::getpriority(which as _, id as _);
        if priority == -1 && *errno_location() != 0 {
            return Err(std::io::Error::last_os_error());
        }
        Ok(priority)
    }
}

#[cfg(unix)]
fn set_priority(who: Who, id: u32, priority: i32) -> Result<(), std::io::Error> {
    let which = match who {
        Who::Process => libc::PRIO_PROCESS,
        Who::Group => libc::PRIO_PGRP,
        Who::User => libc::PRIO_USER,
    };
    if unsafe { libc::setpriority(which as _, id as _, priority) } == -1 {
        return Err(std::io::Error::last_os_error());
    }
    Ok(())
}

#[cfg(not(unix))]
fn get_priority(_who: Who, _id: u32) -> Result<i32, std::io::Error> {
    Err(std::io::Error::from(std::io::ErrorKind::Unsupported))
}

#[cfg(not(unix))]
fn set_priority(_who: Who, _id: u32, _priority: i32) -> Result<(), std::io::Error> {
    Err(std::io::Error::from(std::io::ErrorKind::Unsupported))
}

/// Strip the " (os error N)" suffix of an io::Error to get the plain strerror text.
fn strerror(err: &std::io::Error) -> String {
    let text = err.to_string();
    match text.find(" (os error") {
        Some(pos) => text[..pos].to_string(),
        None => text,
    }
}

fn donice(who: Who, id: u32, priority: i32, relative: bool) -> bool {
    let name = who.name();
    let old = match get_priority(who, id) {
        Ok(old) => old,
        Err(e) => {
            uucore::show_error!("failed to get priority for {id} ({name}): {}", strerror(&e));
            return false;
        }
    };
    let new = if relative {
        old.saturating_add(priority)
    } else {
        priority
    }
    .clamp(-20, 19);
    if let Err(e) = set_priority(who, id, new) {
        uucore::show_error!("failed to set priority for {id} ({name}): {}", strerror(&e));
        return false;
    }
    match get_priority(who, id) {
        Ok(new) => {
            println!("{id} ({name}) old priority {old}, new priority {new}");
            true
        }
        Err(e) => {
            uucore::show_error!("failed to get priority for {id} ({name}): {}", strerror(&e));
            false
        }
    }
}

fn user_id(name: &str) -> Option<u32> {
    #[cfg(unix)]
    if let Ok(cname) = std::ffi::CString::new(name) {
        let pwd = unsafe { libc::getpwnam(cname.as_ptr()) };
        if !pwd.is_null() {
            return Some(unsafe { (*pwd).pw_uid });
        }
    }
    parse_long(name).and_then(|id| u32::try_from(id).ok())
}

fn not_enough_arguments() -> Box<dyn uucore::error::UError> {
    USimpleError::new(
        1,
        format!(
            "not enough arguments\nTry '{} --help' for more information.",
            uucore::util_name()
        ),
    )
}

#[uucore::main]
pub fn uumain(args: impl uucore::Args) -> UResult<()> {
    let args: Vec<String> = args
        .skip(1)
        .map(|a| a.to_string_lossy().into_owned())
        .collect();

    // Like util-linux, the arguments are not parsed with getopt: the
    // priority comes first, everything after it is a list of ids that can be
    // interleaved with -p/-g/-u.
    if let [arg] = args.as_slice() {
        match arg.as_str() {
            "-h" | "--help" => {
                uu_app().print_help()?;
                return Ok(());
            }
            "-V" | "--version" => {
                println!("{} {}", uucore::util_name(), crate_version!());
                return Ok(());
            }
            _ => {}
        }
    }
    if args.len() < 2 {
        return Err(not_enough_arguments());
    }

    let posix = std::env::var_os("POSIXLY_CORRECT").is_some();
    let (relative, priority_arg, ids) = match args[0].as_str() {
        "-n" => (posix, &args[1], &args[2..]),
        "--priority" => (false, &args[1], &args[2..]),
        "--relative" => (true, &args[1], &args[2..]),
        _ => (false, &args[0], &args[1..]),
    };
    if ids.is_empty() {
        return Err(not_enough_arguments());
    }
    let Some(priority) = parse_long(priority_arg) else {
        return Err(USimpleError::new(
            1,
            format!(
                "invalid priority '{priority_arg}'\nTry '{} --help' for more information.",
                uucore::util_name()
            ),
        ));
    };
    // procps keeps the C int conversion of the strtol() result
    let priority = priority as i32;

    let mut who = Who::Process;
    let mut ok = true;
    for arg in ids {
        match arg.as_str() {
            "-g" | "--pgrp" => {
                who = Who::Group;
                continue;
            }
            "-u" | "--user" => {
                who = Who::User;
                continue;
            }
            "-p" | "--pid" => {
                who = Who::Process;
                continue;
            }
            _ => {}
        }
        let id = if who == Who::User {
            let Some(id) = user_id(arg) else {
                uucore::show_error!("unknown user {arg}");
                ok = false;
                continue;
            };
            id
        } else {
            match parse_long(arg).and_then(|id| i32::try_from(id).ok()) {
                Some(id) if id >= 0 => id as u32,
                _ => {
                    uucore::show_error!("bad {} value: {arg}", who.name());
                    ok = false;
                    continue;
                }
            }
        };
        ok &= donice(who, id, priority, relative);
    }
    if !ok {
        set_exit_code(1);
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
            Arg::new("priority")
                .value_name("PRIORITY")
                .help("The new nice value, absolute unless --relative is given")
                .required(true),
        )
        .arg(
            Arg::new("id")
                .value_name("ID")
                .help("Process, process group (-g) or user (-u) identifiers")
                .num_args(0..),
        )
}
