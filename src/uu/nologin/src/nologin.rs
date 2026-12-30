// This file is part of the uutils util-linux package.
//
// For the full copyright and license information, please view the LICENSE
// file that was distributed with this source code.

use clap::{crate_version, Arg, ArgAction, Command};
use std::fs;
use uucore::{
    error::{set_exit_code, UResult},
    format_usage, help_about, help_usage,
};

const ABOUT: &str = help_about!("nologin.md");
const USAGE: &str = help_usage!("nologin.md");

#[uucore::main]
pub fn uumain(args: impl uucore::Args) -> UResult<()> {
    // Like util-linux, --help and --version print their text but still exit
    // 1, an unknown option is a usage error, and operands are ignored.
    if let Err(err) = uu_app().try_get_matches_from(args) {
        let _ = err.print();
        set_exit_code(1);
        return Ok(());
    }

    // Try to read custom message from /etc/nologin.txt
    let message = match fs::read_to_string("/etc/nologin.txt") {
        Ok(content) => content.trim().to_string(),
        Err(_) => "This account is currently not available.".to_string(),
    };

    println!("{}", message);
    set_exit_code(1);
    Ok(())
}

pub fn uu_app() -> Command {
    Command::new(uucore::util_name())
        .version(crate_version!())
        .about(ABOUT)
        .override_usage(format_usage(USAGE))
        .infer_long_args(true)
        .arg(
            Arg::new("command")
                .short('c')
                .long("command")
                .value_name("command")
                .help("does nothing (for compatibility)"),
        )
        .arg(
            Arg::new("init-file")
                .long("init-file")
                .value_name("file")
                .help("does nothing (for compatibility)"),
        )
        .arg(
            Arg::new("interactive")
                .short('i')
                .long("interactive")
                .help("does nothing (for compatibility)")
                .action(ArgAction::SetTrue),
        )
        .arg(
            Arg::new("login")
                .short('l')
                .long("login")
                .help("does nothing (for compatibility)")
                .action(ArgAction::SetTrue),
        )
        .arg(
            Arg::new("noprofile")
                .long("noprofile")
                .help("does nothing (for compatibility)")
                .action(ArgAction::SetTrue),
        )
        .arg(
            Arg::new("norc")
                .long("norc")
                .help("does nothing (for compatibility)")
                .action(ArgAction::SetTrue),
        )
        .arg(
            Arg::new("posix")
                .long("posix")
                .help("does nothing (for compatibility)")
                .action(ArgAction::SetTrue),
        )
        .arg(
            Arg::new("rcfile")
                .long("rcfile")
                .value_name("file")
                .help("does nothing (for compatibility)"),
        )
        .arg(
            Arg::new("restricted")
                .short('r')
                .long("restricted")
                .help("does nothing (for compatibility)")
                .action(ArgAction::SetTrue),
        )
        // util-linux ignores operands.
        .arg(
            Arg::new("operands")
                .num_args(0..)
                .hide(true)
                .action(ArgAction::Append),
        )
}
