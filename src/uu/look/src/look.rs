// This file is part of the uutils util-linux package.
//
// For the full copyright and license information, please view the LICENSE
// file that was distributed with this source code.

use clap::{crate_version, Arg, ArgAction, Command};
use std::ffi::OsString;
use std::fs::File;
use std::io::Read;
use std::io::{self, Write};
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use uucore::error::{set_exit_code, strip_errno, UResult, USimpleError};
use uucore::{format_usage, help_about, help_usage};

const ABOUT: &str = help_about!("look.md");
const USAGE: &str = help_usage!("look.md");

const DEFAULT_DICTIONARY: &str = "/usr/share/dict/words";
const ALTERNATIVE_DICTIONARY: &str = "/usr/share/dict/web2";

mod options {
    pub const ALTERNATIVE: &str = "alternative";
    pub const ALPHANUM: &str = "alphanum";
    pub const IGNORE_CASE: &str = "ignore-case";
    pub const TERMINATE: &str = "terminate";
    pub const ARGS: &str = "args";
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Cmp {
    Less,
    Equal,
    Greater,
}

/// How lines are compared with the search string.
#[derive(Clone, Copy)]
struct Rules {
    /// `-f`: ASCII letters are compared without regard to case
    fold: bool,
    /// `-d`: only blanks and alphanumeric characters count
    alnum_only: bool,
}

impl Rules {
    fn fold(self, byte: u8) -> u8 {
        if self.fold {
            byte.to_ascii_lowercase()
        } else {
            byte
        }
    }

    fn counts(self, byte: u8) -> bool {
        !self.alnum_only || byte.is_ascii_alphanumeric() || byte == b' ' || byte == b'\t'
    }
}

#[uucore::main]
pub fn uumain(args: impl uucore::Args) -> UResult<()> {
    let matches = uu_app().try_get_matches_from(args)?;
    let operands: Vec<OsString> = matches
        .get_many::<OsString>(options::ARGS)
        .map(|values| values.cloned().collect())
        .unwrap_or_default();

    if operands.is_empty() || operands.len() > 2 {
        return Err(USimpleError::new(
            1,
            format!(
                "bad usage\nTry '{} --help' for more information.",
                uucore::util_name()
            ),
        ));
    }

    let mut search = operands[0].clone().into_vec();
    let mut rules = Rules {
        fold: matches.get_flag(options::IGNORE_CASE),
        alnum_only: matches.get_flag(options::ALPHANUM),
    };
    let file = match operands.get(1) {
        Some(file) => file.clone(),
        None => {
            // The dictionary is always compared in dictionary order, ignoring case.
            rules = Rules {
                fold: true,
                alnum_only: true,
            };
            if matches.get_flag(options::ALTERNATIVE) {
                OsString::from(ALTERNATIVE_DICTIONARY)
            } else {
                // $WORDLIST replaces the default dictionary when it can be read.
                std::env::var_os("WORDLIST")
                    .filter(|path| File::open(path).is_ok())
                    .unwrap_or_else(|| OsString::from(DEFAULT_DICTIONARY))
            }
        }
    };

    // The string ends after the first termination character.
    if let Some(terminate) = matches.get_one::<OsString>(options::TERMINATE) {
        if let Some(&byte) = terminate.as_bytes().first() {
            if let Some(position) = search.iter().position(|&b| b == byte) {
                search.truncate(position + 1);
            }
        }
    }
    if rules.alnum_only {
        search.retain(|&b| rules.counts(b));
    }
    if rules.fold {
        search.make_ascii_lowercase();
    }

    let name = file.to_string_lossy().into_owned();
    let fail = |reason: &str| USimpleError::new(1, format!("{name}: {reason}"));
    let mut file = File::open(&file).map_err(|e| fail(&strip_errno(&e)))?;
    let metadata = file.metadata().map_err(|e| fail(&strip_errno(&e)))?;
    if metadata.is_dir() {
        // The reference maps the file and cannot map a directory.
        return Err(fail("No such device"));
    }
    // The reference maps st_size bytes: a pipe, a device or a /proc file has
    // none, and is refused rather than read.
    if metadata.len() == 0 {
        return Err(fail("Invalid argument"));
    }
    let mut data = Vec::new();
    Read::by_ref(&mut file)
        .take(metadata.len())
        .read_to_end(&mut data)
        .map_err(|e| fail(&strip_errno(&e)))?;
    if data.is_empty() {
        return Err(fail("Invalid argument"));
    }

    match look(&search, &data, rules) {
        Some(start) => {
            let mut out = io::stdout().lock();
            print_from(&search, &data, start, rules, &mut out)
                .and_then(|()| out.flush())
                .or_else(|e| {
                    if e.kind() == io::ErrorKind::BrokenPipe {
                        Ok(())
                    } else {
                        Err(USimpleError::new(
                            1,
                            format!("write error: {}", strip_errno(&e)),
                        ))
                    }
                })?;
            Ok(())
        }
        None => {
            set_exit_code(1);
            Ok(())
        }
    }
}

/// Compare the search string with the line starting at `p`.
///
/// `Less` means the string sorts before the line.
fn compare(search: &[u8], data: &[u8], mut p: usize, rules: Rules) -> Cmp {
    let back = data.len();
    let mut i = 0;
    while i < search.len() && p < back && data[p] != b'\n' {
        let mut byte = rules.fold(data[p]);
        if rules.alnum_only {
            while p < back && data[p] != b'\n' && !rules.counts(byte) {
                p += 1;
                if p >= back {
                    break;
                }
                byte = rules.fold(data[p]);
            }
            if p >= back || data[p] == b'\n' {
                break;
            }
        }
        if search[i] != byte {
            return if search[i] < byte {
                Cmp::Less
            } else {
                Cmp::Greater
            };
        }
        i += 1;
        p += 1;
    }
    if i < search.len() {
        Cmp::Greater
    } else {
        Cmp::Equal
    }
}

/// The position after the next newline at or after `p`.
fn skip_past_newline(data: &[u8], p: usize, back: usize) -> usize {
    match data[p..back].iter().position(|&b| b == b'\n') {
        Some(offset) => p + offset + 1,
        None => back,
    }
}

/// Find the first line that starts with the string, like the reference: a
/// binary search that only works on sorted input (and gives its own answer on
/// unsorted input), then a linear scan.
fn look(search: &[u8], data: &[u8], rules: Rules) -> Option<usize> {
    let mut front = 0;
    let mut back = data.len();
    let mut p = skip_past_newline(data, front + (back - front) / 2, back);
    while p < back && back > front {
        if compare(search, data, p, rules) == Cmp::Greater {
            front = p;
        } else {
            back = p;
        }
        p = skip_past_newline(data, front + (back - front) / 2, back);
    }

    let back = data.len();
    while front < back {
        match compare(search, data, front, rules) {
            Cmp::Equal => return Some(front),
            Cmp::Less => return None,
            Cmp::Greater => front = skip_past_newline(data, front, back),
        }
    }
    None
}

fn print_from(
    search: &[u8],
    data: &[u8],
    mut front: usize,
    rules: Rules,
    out: &mut impl Write,
) -> io::Result<()> {
    while front < data.len() && compare(search, data, front, rules) == Cmp::Equal {
        let end = skip_past_newline(data, front, data.len());
        out.write_all(&data[front..end])?;
        front = end;
    }
    Ok(())
}

pub fn uu_app() -> Command {
    Command::new(uucore::util_name())
        .version(crate_version!())
        .about(ABOUT)
        .override_usage(format_usage(USAGE))
        .infer_long_args(true)
        .args_override_self(true)
        .arg(
            Arg::new(options::ALTERNATIVE)
                .short('a')
                .long("alternative")
                .help("use the alternative dictionary")
                .action(ArgAction::SetTrue),
        )
        .arg(
            Arg::new(options::ALPHANUM)
                .short('d')
                .long("alphanum")
                .help("compare only blanks and alphanumeric characters")
                .action(ArgAction::SetTrue),
        )
        .arg(
            Arg::new(options::IGNORE_CASE)
                .short('f')
                .long("ignore-case")
                .help("ignore case differences when comparing")
                .action(ArgAction::SetTrue),
        )
        .arg(
            Arg::new(options::TERMINATE)
                .short('t')
                .long("terminate")
                .value_name("char")
                .help("define the string-termination character")
                .value_parser(clap::value_parser!(OsString))
                .action(ArgAction::Set),
        )
        .arg(
            Arg::new(options::ARGS)
                .value_name("string")
                .value_parser(clap::value_parser!(OsString))
                .action(ArgAction::Append)
                .num_args(0..),
        )
}
