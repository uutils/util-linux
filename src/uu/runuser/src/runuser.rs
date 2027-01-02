// This file is part of the uutils util-linux package.
//
// For the full copyright and license information, please view the LICENSE
// file that was distributed with this source code.

use clap::{crate_version, Arg, ArgAction, ArgGroup, Command};
use uucore::error::UResult;
use uucore::format_usage;

const ABOUT: &str = "run a command with substitute user and group ID";
const USAGE: &str = "\
{} [options] -u user [[--] command [argument...]]
{} [options] [-] [user [argument...]]";

#[cfg(target_os = "linux")]
mod errors;
#[cfg(target_os = "linux")]
mod linux {
    use crate::errors::RunuserError;
    use nix::unistd::{initgroups, setgid, setgroups, setuid, Gid, Uid};
    use std::env::{set_current_dir, var};
    use std::ffi::CString;
    use std::os::unix::process::ExitStatusExt;
    use std::path::PathBuf;
    use std::process::Command as RunCommand;

    #[cfg(target_os = "linux")]
    pub fn set_ids(user: &str, uid: Uid, gid: Gid, supp_gids: &[Gid]) -> Result<(), RunuserError> {
        if supp_gids.is_empty() {
            let c_user = CString::new(user).unwrap();
            initgroups(&c_user, gid)
                .map_err(|e| RunuserError::SetWholeGroupFailed(user.to_string(), e))?;
        } else {
            let mut supp_gids = supp_gids.to_vec();
            if !supp_gids.contains(&gid) {
                supp_gids.push(gid);
            }
            setgroups(supp_gids.as_slice()).map_err(RunuserError::SetSuppGroupsFailed)?;
        }
        setgid(gid).map_err(|e| RunuserError::SetGidFailed(gid, e))?;
        setuid(uid).map_err(|e| RunuserError::SetUidFailed(uid, e))?;

        Ok(())
    }

    pub fn prepare_env(
        cmd: &mut RunCommand,
        home_dir: &PathBuf,
        shell_path: &str,
        username: &str,
        preserve_env: bool,
        whitelist_env: &Vec<String>,
        is_login: bool,
    ) {
        // TODO: We're supposed to parse login.defs, aren't we?
        const ROOT_PATH: &str = "/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin";
        const NONROOT_PATH: &str = "/usr/local/bin:/usr/bin:/bin";

        if is_login {
            if preserve_env {
                eprintln!("--preserve-environment is ignored in case `--login` is enabled");
            }
            cmd.env_clear();
            match username {
                "root" => {
                    cmd.env("PATH", ROOT_PATH);
                }
                _ => {
                    cmd.env("PATH", NONROOT_PATH);
                }
            }
            set_current_dir(home_dir).unwrap_or_else(|e| {
                eprintln!(
                    "Failed to change directory to {}: {}",
                    home_dir.display(),
                    e
                );
            });
            cmd.env("HOME", home_dir);
            cmd.env("SHELL", shell_path);
            cmd.env("USER", username);
            cmd.env("LOGNAME", username);
            for item in ["TERM", "COLORTERM", "NO_COLOR"] {
                if let Ok(val) = var(item) {
                    cmd.env(item, val);
                }
            }
        } else {
            if !preserve_env {
                cmd.env("HOME", home_dir);
                cmd.env("SHELL", shell_path);
                if username != "root" {
                    cmd.env("USER", username);
                    cmd.env("LOGNAME", username);
                }
            }
        }
        for item in whitelist_env {
            if !["HOME", "USER", "LOGNAME", "SHELL", "PATH"].contains(&item.as_str()) {
                if let Ok(val) = var(item) {
                    cmd.env(item, val);
                }
            }
        }
    }

    #[cfg(target_os = "linux")]
    pub fn run(cmd: &mut RunCommand) -> Result<i32, RunuserError> {
        let status = cmd
            .spawn()
            .map_err(|e| match e.kind() {
                std::io::ErrorKind::NotFound => RunuserError::CommandNotFound,
                _ => RunuserError::ProcessSpawnFailed(e),
            })?
            .wait()
            .map_err(RunuserError::ProcessWaitFailed)?;

        Ok(status.code().unwrap_or(128 + status.signal().unwrap_or(0)))
    }

    #[cfg(target_os = "linux")]
    pub fn pick_shell(
        arg: Option<&str>,
        preserve_env: bool,
        is_login: bool,
        shell_passwd: Option<&str>,
    ) -> String {
        let second_option = match preserve_env && !is_login {
            true => var("SHELL").ok().filter(|val| !val.is_empty()).unwrap_or(
                shell_passwd
                    .filter(|val| !val.is_empty())
                    .unwrap_or("/bin/sh")
                    .to_string(),
            ),
            false => shell_passwd
                .filter(|val| !val.is_empty())
                .unwrap_or("/bin/sh")
                .to_string(),
        };
        arg.unwrap_or(&second_option).to_string()
    }
}

#[cfg(target_os = "linux")]
use linux::*;
#[cfg(target_os = "linux")]
use uucore::error::ExitCode;

#[cfg(target_os = "linux")]
#[uucore::main]
pub fn uumain(args: impl uucore::Args) -> UResult<()> {
    use crate::errors::RunuserError;
    use nix::unistd::{setsid, Group, User};
    use std::os::unix::process::CommandExt;
    use std::path::Path;
    use std::process::Command as RunCommand;

    let matches = uu_app().try_get_matches_from(args)?;

    let mut is_login = false;
    let mut command_args = Vec::new();

    if *matches.get_one::<bool>("login").unwrap_or(&false) {
        is_login = true;
    }
    if *matches.get_one::<bool>("fast").unwrap_or(&false) {
        command_args.push("-f".to_string());
    }
    if matches.contains_id("cmd") {
        let command = match matches.get_one::<String>("session_command") {
            Some(cmd) => cmd,
            None => matches.get_one::<String>("command").unwrap(),
        };
        command_args.push("-c".to_string());
        command_args.push(command.to_string());
    }

    let supp_gids = if let Some(supp_groups) = matches.get_many::<String>("supp_group") {
        let mut supp_gids = Vec::new();

        for supp_group in supp_groups {
            supp_gids.push(
                Group::from_name(supp_group)
                    .map_err(|e| RunuserError::SuppGroupRetrievalFailed(supp_group.clone(), e))?
                    .ok_or(RunuserError::NoSuchSuppGroup(supp_group.clone()))?
                    .gid,
            );
        }

        Some(supp_gids)
    } else {
        None
    };
    let overwritten_gid = if let Some(overwritten_group) = matches.get_one::<String>("group") {
        Some(
            Group::from_name(overwritten_group)
                .map_err(|e| RunuserError::GroupRetrievalFailed(overwritten_group.clone(), e))?
                .ok_or(RunuserError::NoSuchGroup(overwritten_group.clone()))?
                .gid,
        )
    } else {
        match matches.get_one::<String>("supp_group") {
            Some(group_name) => Some(
                Group::from_name(group_name)
                    .map_err(|e| RunuserError::GroupRetrievalFailed(group_name.clone(), e))?
                    .ok_or(RunuserError::NoSuchGroup(group_name.clone()))?
                    .gid,
            ),
            None => None,
        }
    };
    let rest: Vec<String> = matches
        .get_many::<String>("rest")
        .unwrap_or_default()
        .map(|s| s.to_string())
        .collect::<Vec<_>>()
        .to_vec();
    let (username, path, command_args) = match matches.get_one::<String>("user") {
        Some(username) => {
            if rest.is_empty() {
                Err(RunuserError::IncorrectUsage)?;
            }
            let path = rest[0].clone();
            let args = rest[1..].to_vec();

            (Some(username.to_string()), Some(path), args)
        }
        None => {
            let mut rest = rest.clone();
            let mut username: Option<String> = None;

            if let Some(arg) = rest.first() {
                if arg == "-" {
                    is_login = true;
                    rest.remove(0);
                }
            }
            if let Some(arg) = rest.first() {
                username = Some(arg.to_string());
                rest.remove(0);
            }
            command_args.extend(rest.clone());

            (
                username,
                matches.get_one::<String>("shell").cloned(),
                command_args,
            )
        }
    };
    let username = username.unwrap_or("root".to_string());
    let user_info = User::from_name(&username)
        .map_err(|e| RunuserError::UserRetrievalFailed(username.clone(), e))?
        .ok_or(RunuserError::NoSuchUser(username.clone()))?;
    let picked_shell = pick_shell(
        matches.get_one::<String>("shell").cloned().as_deref(),
        *matches.get_one::<bool>("preserve_env").unwrap_or(&false),
        is_login,
        Some(&user_info.shell.to_string_lossy()),
    );
    let cmd_path = path.unwrap_or(picked_shell.clone());
    let mut cmd = RunCommand::new(&cmd_path);

    set_ids(
        &username,
        user_info.uid,
        overwritten_gid.unwrap_or(user_info.gid),
        &supp_gids.unwrap_or(Vec::new()),
    )?;
    cmd.args(&command_args);
    if matches.contains_id("cmd") && matches.get_one::<String>("session_command").is_none() {
        unsafe {
            cmd.pre_exec(|| match setsid() {
                Ok(_) => Ok(()),
                Err(e) => Err(e.into()),
            });
        }
    }

    if matches.get_one::<String>("user").is_none() {
        let arg0 = if let Some(val) = Path::new(&cmd_path).file_name() {
            val.to_string_lossy().into_owned()
        } else {
            cmd_path.to_string()
        };
        if !is_login {
            cmd.arg0(arg0);
        } else {
            cmd.arg0(format!("-{}", arg0));
        }
    }
    prepare_env(
        &mut cmd,
        &user_info.dir,
        &picked_shell,
        &username,
        *matches.get_one::<bool>("preserve_env").unwrap_or(&false),
        &matches
            .get_many::<String>("whitelist_env")
            .unwrap_or_default()
            .map(|s| s.to_string())
            .collect::<Vec<String>>()
            .to_vec(),
        is_login,
    );
    let status = run(&mut cmd)?;

    if status != 0 {
        return Err(ExitCode::new(status));
    }

    Ok(())
}

// TODO: I haven't found if this code can actually work well
//       on non-linux unix operating systems.
#[cfg(not(target_os = "linux"))]
#[uucore::main]
pub fn uumain(args: impl uucore::Args) -> UResult<()> {
    let _matches = uu_app().try_get_matches_from(args)?;

    Err(uucore::error::USimpleError::new(
        1,
        "`runuser` is only available on linux",
    ))
}

pub fn uu_app() -> Command {
    // TODO: to --pty yet
    Command::new(uucore::util_name())
        .version(crate_version!())
        .about(ABOUT)
        .override_usage(format_usage(USAGE))
        .arg(
            Arg::new("user")
                .short('u')
                .long("user")
                .value_name("user")
                .conflicts_with_all(["shell", "fast", "command", "session_command", "login"]),
        )
        .arg(
            Arg::new("preserve_env")
                .short('p')
                .long("preserve-environment")
                .visible_short_alias('m')
                .action(ArgAction::SetTrue),
        )
        .arg(
            Arg::new("whitelist_env")
                .short('w')
                .long("whitelist-environment")
                .value_name("list")
                .num_args(1)
                .value_delimiter(',')
                .action(ArgAction::Append),
        )
        .arg(
            Arg::new("group")
                .short('g')
                .long("group")
                .value_name("group"),
        )
        .arg(
            Arg::new("supp_group")
                .short('G')
                .long("supp-group")
                .value_name("supp-group")
                .action(ArgAction::Append),
        )
        .arg(
            Arg::new("login")
                .short('l')
                .long("login")
                .action(ArgAction::SetTrue),
        )
        .arg(
            Arg::new("command")
                .short('c')
                .long("command")
                .value_name("command"),
        )
        .arg(
            Arg::new("session_command")
                .long("session-command")
                .value_name("command"),
        )
        .group(ArgGroup::new("cmd").args(["command", "session_command"]))
        .arg(
            Arg::new("fast")
                .short('f')
                .long("fast")
                .action(ArgAction::SetTrue),
        )
        .arg(
            Arg::new("shell")
                .short('s')
                .long("shell")
                .value_name("shell"),
        )
        .arg(Arg::new("rest").num_args(0..).hide(true))
}
