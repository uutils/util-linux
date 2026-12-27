// This file is part of the uutils util-linux package.
//
// For the full copyright and license information, please view the LICENSE
// file that was distributed with this source code.

use clap::{builder::ValueParser, crate_version, Arg, ArgAction, Command};
use uucore::{error::UResult, format_usage};

#[cfg(target_os = "linux")]
mod errors;

const ABOUT: &str = "Copy the specified range(s) from source to destination file.";
const USAGE: &str = "{} [options] <source> <destination> <range>...";
const AFTER_HELP: &str = "\
An empty offset continues where the previous range ended, starting at 0. \
An empty length or 0 copies up to the end of the source. \
For example, `0::5 1::` copies the first 5 bytes and then appends everything from offset 1.";

mod options {
    pub const SOURCE: &str = "source";
    pub const DESTINATION: &str = "destination";
    pub const RANGE: &str = "range";
    pub const RANGE_FILE: &str = "ranges";
    pub const VERBOSE: &str = "verbose";
}

#[cfg(target_os = "linux")]
#[uucore::main]
pub fn uumain(args: impl uucore::Args) -> UResult<()> {
    linux::run(&uu_app().try_get_matches_from(args)?)
}

#[cfg(not(target_os = "linux"))]
#[uucore::main]
pub fn uumain(args: impl uucore::Args) -> UResult<()> {
    let _matches: clap::ArgMatches = uu_app().try_get_matches_from(args)?;

    Err(uucore::error::USimpleError::new(
        1,
        "`copyfilerange` is available only on Linux.",
    ))
}

pub fn uu_app() -> Command {
    Command::new(uucore::util_name())
        .version(crate_version!())
        .about(ABOUT)
        .override_usage(format_usage(USAGE))
        .after_help(AFTER_HELP)
        .infer_long_args(true)
        .arg(
            Arg::new(options::VERBOSE)
                .short('v')
                .long("verbose")
                .help("verbose mode")
                .action(ArgAction::SetTrue),
        )
        .arg(
            Arg::new(options::SOURCE)
                .help("source file")
                .required(true)
                .value_parser(ValueParser::path_buf()),
        )
        .arg(
            Arg::new(options::DESTINATION)
                .help("destination file")
                .required(true)
                .value_parser(ValueParser::path_buf()),
        )
        .arg(
            Arg::new(options::RANGE)
                .help("range(s) of the form source_offset:destination_offset:length")
                .num_args(1..)
                .required_unless_present(options::RANGE_FILE)
                .value_parser(ValueParser::os_string())
                .action(ArgAction::Append),
        )
        .arg(
            Arg::new(options::RANGE_FILE)
                .short('r')
                .long("ranges")
                .help("read range(s) separated by newlines from this file")
                .value_name("file")
                .value_parser(ValueParser::path_buf())
                .action(ArgAction::Append),
        )
}

#[cfg(target_os = "linux")]
mod linux {
    use std::{
        ffi::OsString,
        fs::{File, OpenOptions},
        io::{self, BufRead, BufReader, Write},
        path::{Path, PathBuf},
    };

    use clap::ArgMatches;
    use nix::{errno::Errno, fcntl::copy_file_range};
    use uucore::{error::UResult, parser::parse_size::Parser};

    use crate::{errors::CopyFileRangeError, options};

    /// The units that util-linux accepts. This leaves out `b` for 512-byte blocks
    /// and `%` for a share of the memory, which uucore supports as well.
    const UNITS: &[&str] = &[
        "K", "KiB", "KB", "k", "kiB", "kB", "M", "MiB", "MB", "m", "miB", "mB", "G", "GiB", "GB",
        "g", "giB", "gB", "T", "TiB", "TB", "t", "tiB", "tB", "P", "PiB", "PB", "p", "piB", "pB",
        "E", "EiB", "EB", "e", "eiB", "eB",
    ];

    /// A range as given by the user.
    struct Range {
        /// `None` continues at the position where the previous range ended.
        src_offset: Option<i64>,
        /// `None` continues at the position where the previous range ended.
        dst_offset: Option<i64>,
        /// 0 copies as much data as is available.
        length: i64,
    }

    impl Range {
        fn parse(input: &str) -> Result<Self, CopyFileRangeError> {
            let fields: Vec<&str> = input.trim_start().split(':').collect();
            let [src, dst, length] = fields[..] else {
                return Err(CopyFileRangeError::InvalidRange(input.to_owned()));
            };

            Ok(Self {
                src_offset: parse_field(src, input)?,
                dst_offset: parse_field(dst, input)?,
                length: parse_field(length, input)?.unwrap_or(0),
            })
        }
    }

    /// Parse one field of `range`, which is only used for the error message.
    /// The result is `None` if the field is empty.
    fn parse_field(field: &str, range: &str) -> Result<Option<i64>, CopyFileRangeError> {
        if field.is_empty() {
            return Ok(None);
        }
        let invalid = || CopyFileRangeError::InvalidRange(range.to_owned());

        // uucore reads a unit without a number as 1, util-linux rejects it.
        if !field.starts_with(|c: char| c.is_ascii_digit()) {
            return Err(invalid());
        }
        // TODO: util-linux also accepts fractions (`1.5K`), `1kb`, `1Kib`, `0X2`,
        // `0B11` and `+3`. Support them once uucore's parser can.
        let size = Parser::default()
            .with_allow_list(UNITS)
            .parse_u64(field)
            .map_err(|_| invalid())?;
        // The system call uses signed 64-bit offsets.
        i64::try_from(size).map(Some).map_err(|_| invalid())
    }

    struct Copier<'a> {
        src_path: &'a Path,
        dst_path: &'a Path,
        src: File,
        dst: File,
        /// The size before the first copy. If the source is also the destination,
        /// it may grow, but the appended data must not be copied again.
        src_size: i64,
        src_offset: i64,
        dst_offset: i64,
        verbose: bool,
    }

    impl<'a> Copier<'a> {
        fn open(
            src_path: &'a Path,
            dst_path: &'a Path,
            verbose: bool,
        ) -> Result<Self, CopyFileRangeError> {
            let src = File::open(src_path).map_err(|source| CopyFileRangeError::OpenSource {
                path: src_path.to_owned(),
                source,
            })?;
            let src_size = src
                .metadata()
                .map_err(|source| CopyFileRangeError::Stat {
                    path: src_path.to_owned(),
                    source,
                })?
                .len();
            // Data outside of the copied ranges must be kept.
            let dst = OpenOptions::new()
                .write(true)
                .create(true)
                .truncate(false)
                .open(dst_path)
                .map_err(|source| CopyFileRangeError::OpenDestination {
                    path: dst_path.to_owned(),
                    source,
                })?;

            Ok(Self {
                src_path,
                dst_path,
                src,
                dst,
                src_size: i64::try_from(src_size).unwrap_or(i64::MAX),
                src_offset: 0,
                dst_offset: 0,
                verbose,
            })
        }

        /// Copy the ranges from a file which contains one range per line.
        fn copy_ranges_from_file(&mut self, path: &Path) -> Result<(), CopyFileRangeError> {
            let file = File::open(path).map_err(|source| CopyFileRangeError::OpenRangeFile {
                path: path.to_owned(),
                source,
            })?;

            for line in BufReader::new(file).lines() {
                let line = line.map_err(|source| CopyFileRangeError::ReadRangeFile {
                    path: path.to_owned(),
                    source,
                })?;
                let line = line.trim();
                if line.is_empty() {
                    return Err(CopyFileRangeError::EmptyLine {
                        path: path.to_owned(),
                    });
                }
                self.copy(&Range::parse(line)?)?;
            }
            Ok(())
        }

        fn copy(&mut self, range: &Range) -> Result<(), CopyFileRangeError> {
            self.src_offset = range.src_offset.unwrap_or(self.src_offset);
            self.dst_offset = range.dst_offset.unwrap_or(self.dst_offset);

            if self.src_offset > self.src_size {
                return Err(CopyFileRangeError::OffsetBeyondEnd {
                    path: self.src_path.to_owned(),
                    offset: self.src_offset,
                    size: self.src_size,
                });
            }

            let length = match range.length {
                0 => self.src_size - self.src_offset,
                length => length,
            };
            let mut remaining = length;
            // A single call may copy less than requested.
            while remaining > 0 {
                let (src_offset, dst_offset) = (self.src_offset, self.dst_offset);
                if self.verbose {
                    writeln!(
                        io::stdout(),
                        "copy_file_range {} to {} {src_offset}:{dst_offset}:{remaining}",
                        self.src_path.display(),
                        self.dst_path.display(),
                    )
                    .map_err(CopyFileRangeError::WriteOutput)?;
                }

                let copied = match copy_file_range(
                    &self.src,
                    Some(&mut self.src_offset),
                    &self.dst,
                    Some(&mut self.dst_offset),
                    usize::try_from(remaining).unwrap_or(usize::MAX),
                ) {
                    // The end of the source was reached.
                    Ok(0) => break,
                    Ok(copied) => copied,
                    Err(Errno::EINTR) => continue,
                    Err(errno) => {
                        return Err(CopyFileRangeError::CopyFailed {
                            src_path: self.src_path.to_owned(),
                            dst_path: self.dst_path.to_owned(),
                            src_offset,
                            dst_offset,
                            length,
                            remaining,
                            source: errno.into(),
                        });
                    }
                };
                // The kernel never copies more than requested, so this fits.
                remaining -= copied as i64;
            }
            Ok(())
        }
    }

    pub fn run(matches: &ArgMatches) -> UResult<()> {
        // Both arguments are required, so clap guarantees that they are present.
        let source = matches.get_one::<PathBuf>(options::SOURCE).unwrap();
        let destination = matches.get_one::<PathBuf>(options::DESTINATION).unwrap();
        let mut copier = Copier::open(source, destination, matches.get_flag(options::VERBOSE))?;

        // Each range is copied before the next one is parsed, and range files come before the ranges from the command line.
        for path in matches
            .get_many::<PathBuf>(options::RANGE_FILE)
            .unwrap_or_default()
        {
            copier.copy_ranges_from_file(path)?;
        }
        for range in matches
            .get_many::<OsString>(options::RANGE)
            .unwrap_or_default()
        {
            copier.copy(&Range::parse(&range.to_string_lossy())?)?;
        }
        Ok(())
    }

    #[cfg(test)]
    mod tests {
        use super::Range;

        #[test]
        fn parse_units() {
            for (input, length) in [
                ("::1K", 1024),
                ("::1KiB", 1024),
                ("::1KB", 1000),
                ("::0x1b", 27),
                ("::0b11", 3),
                ("::010", 8),
            ] {
                assert_eq!(Range::parse(input).unwrap().length, length, "{input:?}");
            }
        }

        #[test]
        fn parse_invalid() {
            for input in [
                "",
                "5",
                "1:2",
                "0:0:3:4",
                "a:0:1",
                "-1:0:1",
                "::K",
                "::1b",
                "::1%",
                "::3x",
                "::1.5",
                "::.5K",
                "::08",
                "9223372036854775808:0:1",
                "99999999999999999999:0:1",
            ] {
                assert!(Range::parse(input).is_err(), "{input:?}");
            }
        }
    }
}
