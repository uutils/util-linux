// This file is part of the uutils util-linux package.
//
// For the full copyright and license information, please view the LICENSE
// file that was distributed with this source code.

use clap::{crate_version, Arg, ArgAction, ArgMatches, Command};
#[cfg(target_family = "unix")]
use uucore::error::{set_exit_code, UIoError, USimpleError};
use uucore::{error::UResult, format_usage};

const ABOUT: &str = "enables or disables displaying messages from other users";
const USAGE: &str = "{} [option] [y|n]";

#[cfg(target_family = "unix")]
pub fn do_mesg(matches: &ArgMatches, enable: Option<&str>) -> UResult<()> {
    use nix::sys::stat::{fchmod, fstat, Mode};
    use std::io;
    use std::{io::IsTerminal, os::fd::AsFd};

    for fd in &[
        std::io::stdin().as_fd(),
        std::io::stdout().as_fd(),
        std::io::stderr().as_fd(),
    ] {
        if fd.is_terminal() {
            let st = fstat(fd.as_fd()).map_err(|e| USimpleError::new(1, e.desc()))?;
            if let Some(enable) = enable {
                // Both the group and the others write bits are changed.
                let new_mode = if enable == "y" {
                    st.st_mode | 0o022
                } else {
                    st.st_mode & !0o022
                };
                fchmod(fd.as_fd(), Mode::from_bits_retain(new_mode))
                    .map_err(|e| USimpleError::new(1, e.desc()))?;
                if enable == "n" {
                    set_exit_code(1);
                }
                if matches.get_flag("verbose") {
                    println!(
                        "write access to your terminal is {}",
                        if enable == "y" { "allowed" } else { "denied" }
                    );
                }
            } else if st.st_mode & 0o022 != 0 {
                println!("is y");
            } else {
                set_exit_code(1);
                println!("is n");
            }
            return Ok(());
        }
    }
    Err(UIoError::new(
        io::ErrorKind::Other,
        "stdin/stdout/stderr is not a terminal",
    ))
}

/// Like the reference, only the first letter of the argument matters, in
/// either case, and anything after the first argument is ignored.
#[cfg(target_family = "unix")]
fn parse_enable(matches: &ArgMatches) -> UResult<Option<&'static str>> {
    match matches.get_one::<String>("enable") {
        None => Ok(None),
        Some(arg) => match arg.chars().next() {
            Some('y' | 'Y') => Ok(Some("y")),
            Some('n' | 'N') => Ok(Some("n")),
            _ => Err(USimpleError::new(
                1,
                format!(
                    "invalid argument: {arg}\nTry '{} --help' for more information.",
                    uucore::util_name()
                ),
            )),
        },
    }
}

#[cfg(target_family = "unix")]
#[uucore::main]
pub fn uumain(args: impl uucore::Args) -> UResult<()> {
    let matches = uu_app().try_get_matches_from(args)?;
    let enable = parse_enable(&matches)?;
    if let Err(e) = do_mesg(&matches, enable) {
        // A bad argument is a usage error (1), a terminal problem is 2.
        set_exit_code(2);
        uucore::show_error!("{}", e);
    };
    Ok(())
}

#[cfg(not(target_family = "unix"))]
#[uucore::main]
pub fn uumain(args: impl uucore::Args) -> UResult<()> {
    let _matches: ArgMatches = uu_app().try_get_matches_from(args)?;

    Err(uucore::error::USimpleError::new(
        1,
        "`mesg` is available only on Unix platforms.",
    ))
}

pub fn uu_app() -> Command {
    Command::new(uucore::util_name())
        .version(crate_version!())
        .about(ABOUT)
        .override_usage(format_usage(USAGE))
        .infer_long_args(true)
        .arg(
            Arg::new("verbose")
                .short('v')
                .long("verbose")
                .help("Explain what is being done")
                .action(ArgAction::SetTrue)
                .overrides_with("verbose"),
        )
        .arg(
            Arg::new("enable")
                .help("Whether to allow or disallow messages")
                .num_args(0..)
                .action(ArgAction::Append),
        )
}
