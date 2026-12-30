// This file is part of the uutils util-linux package.
//
// For the full copyright and license information, please view the LICENSE
// file that was distributed with this source code.

use clap::{crate_version, Command};
use clap::{parser::ValuesRef, Arg, ArgAction};
use std::env;
use std::io::{BufRead, BufReader, Read, Write};
use uucore::{
    error::{set_exit_code, strip_errno, UResult, USimpleError},
    format_usage,
    i18n::{get_ctype_encoding, UEncoding},
};

const ABOUT: &str = "Reverse lines characterwise.";
const USAGE: &str = "{} [options] [file ...]";

mod options {
    pub const FILE: &str = "file";
    pub const ZERO: &str = "zero";
}

fn reverse_record(buf: &mut [u8], utf8_locale: bool) {
    let valid_utf8 = utf8_locale && std::str::from_utf8(buf).is_ok();
    buf.reverse();
    if valid_utf8 {
        let mut start = 0;
        for end in 0..buf.len() {
            if buf[end] & 0xc0 != 0x80 {
                buf[start..=end].reverse();
                start = end + 1;
            }
        }
    }
}

#[uucore::main]
pub fn uumain(args: impl uucore::Args) -> UResult<()> {
    let matches: clap::ArgMatches = uu_app().try_get_matches_from(args)?;
    let files = matches.get_many::<String>(options::FILE);
    let zero = matches.get_flag(options::ZERO);

    let sep = if zero { b'\0' } else { b'\n' };

    match rev_inputs(files, sep) {
        Err(e) if e.kind() != std::io::ErrorKind::BrokenPipe => Err(USimpleError::new(
            1,
            format!("write error: {}", strip_errno(&e)),
        )),
        _ => Ok(()),
    }
}

fn rev_inputs(files: Option<ValuesRef<'_, String>>, sep: u8) -> std::io::Result<()> {
    if let Some(files) = files {
        for path in files {
            let Ok(file) = std::fs::File::open(path) else {
                uucore::error::set_exit_code(1);
                uucore::show_error!("cannot open {path}: No such file or directory");
                continue;
            };
            rev_stream(file, sep, path)?;
        }
    } else {
        let stdin = std::io::stdin().lock();
        rev_stream(stdin, sep, "stdin")?;
    }

    Ok(())
}

fn rev_stream(stream: impl Read, sep: u8, name: &str) -> std::io::Result<()> {
    let mut stdout = std::io::stdout().lock();
    let mut stream = BufReader::new(stream);
    let mut buf = Vec::with_capacity(4096);
    let utf8_locale = get_ctype_encoding() == UEncoding::Utf8;
    loop {
        buf.clear();
        if let Err(e) = stream.read_until(sep, &mut buf) {
            set_exit_code(1);
            uucore::show_error!("cannot read {name}: {e}");
            break;
        }
        if buf.last().copied() == Some(sep) {
            buf.pop();
            reverse_record(&mut buf, utf8_locale);
            buf.push(sep);
            stdout.write_all(&buf)?;
        } else {
            reverse_record(&mut buf, utf8_locale);
            stdout.write_all(&buf)?;
            break;
        }
    }
    stdout.flush()
}

pub fn uu_app() -> Command {
    Command::new(uucore::util_name())
        .version(crate_version!())
        .about(ABOUT)
        .override_usage(format_usage(USAGE))
        .infer_long_args(true)
        .arg(
            Arg::new(options::FILE)
                .value_name("FILE")
                .help("Paths of files to reverse")
                .index(1)
                .action(ArgAction::Set)
                .num_args(1..),
        )
        .arg(
            Arg::new(options::ZERO)
                .short('0')
                .long("zero")
                .help("Zero termination. Use the byte '\\0' as line separator.")
                .action(ArgAction::SetTrue),
        )
}
