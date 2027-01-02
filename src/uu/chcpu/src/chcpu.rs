// This file is part of the uutils util-linux package.
//
// For the full copyright and license information, please view the LICENSE
// file that was distributed with this source code.

// Remove this if the tool is ported to Non-UNIX platforms.
#![cfg_attr(not(unix), allow(dead_code))]

mod errors;
#[cfg(unix)]
mod sysfs;

use std::str::FromStr;
use std::{fmt, str};

use clap::builder::{EnumValueParser, PossibleValue};
use clap::{Arg, ArgAction, ArgGroup, Command, ValueEnum, crate_version};
use rangemap::RangeInclusiveSet;
use uucore::{error::UResult, format_usage};

use crate::errors::ChCpuError;

mod options {
    pub static ENABLE: &str = "enable";
    pub static DISABLE: &str = "disable";
    pub static CONFIGURE: &str = "configure";
    pub static DECONFIGURE: &str = "deconfigure";
    pub static CPU_LIST: &str = "cpu-list";
    pub static DISPATCH: &str = "dispatch";
    pub static MODE: &str = "mode";
    pub static RESCAN: &str = "rescan";
}

const ABOUT: &str = "configure CPUs in a multi-processor system.";
const USAGE: &str = "\
{} {-e|--enable|-d|--disable|-c|--configure|-g|--deconfigure} cpu-list
{} {-p|--dispatch} mode
{} {-r|--rescan}
{} {-V|--version}
{} {-h|--help}";

#[uucore::main]
pub fn uumain(args: impl uucore::Args) -> UResult<()> {
    let args = uu_app().try_get_matches_from_mut(args)?;

    if args.contains_id(options::ENABLE) {
        let cpu_list = args
            .get_one::<CpuList>(options::ENABLE)
            .expect("cpu-list is required");

        enable_cpu(cpu_list, true)?;
    } else if args.contains_id(options::DISABLE) {
        let cpu_list = args
            .get_one::<CpuList>(options::DISABLE)
            .expect("cpu-list is required");

        enable_cpu(cpu_list, false)?;
    } else if args.contains_id(options::CONFIGURE) {
        let cpu_list = args
            .get_one::<CpuList>(options::CONFIGURE)
            .expect("cpu-list is required");

        configure_cpu(cpu_list, true)?;
    } else if args.contains_id(options::DECONFIGURE) {
        let cpu_list = args
            .get_one::<CpuList>(options::DECONFIGURE)
            .expect("cpu-list is required");

        configure_cpu(cpu_list, false)?;
    } else if args.contains_id(options::DISPATCH) {
        let dispatch_mode = args
            .get_one::<DispatchMode>(options::DISPATCH)
            .expect("mode is required");

        set_dispatch_mode(*dispatch_mode)?;
    } else if args.get_flag(options::RESCAN) {
        rescan_cpus()?;
    } else {
        unimplemented!();
    }

    Ok(())
}

impl ValueEnum for DispatchMode {
    fn value_variants<'a>() -> &'a [Self] {
        &[Self::Horizontal, Self::Vertical]
    }

    fn to_possible_value<'a>(&self) -> Option<PossibleValue> {
        Some(match self {
            Self::Horizontal => {
                PossibleValue::new("horizontal").help("workload spread across all available CPUs")
            }
            Self::Vertical => {
                PossibleValue::new("vertical").help("workload concentrated on few CPUs")
            }
        })
    }
}

pub fn uu_app() -> Command {
    Command::new(uucore::util_name())
        .version(crate_version!())
        .about(ABOUT)
        .override_usage(format_usage(USAGE))
        .infer_long_args(true)
        .arg_required_else_help(true)
        .arg(
            Arg::new(options::ENABLE)
                .short('e')
                .long(options::ENABLE)
                .value_name(options::CPU_LIST)
                .value_parser(CpuList::from_str)
                .action(ArgAction::Set)
                .overrides_with(options::ENABLE)
                .help("enable CPUs"),
        )
        .arg(
            Arg::new(options::DISABLE)
                .short('d')
                .long(options::DISABLE)
                .value_name(options::CPU_LIST)
                .value_parser(CpuList::from_str)
                .action(ArgAction::Set)
                .overrides_with(options::DISABLE)
                .help("disable CPUs"),
        )
        .arg(
            Arg::new(options::CONFIGURE)
                .short('c')
                .long(options::CONFIGURE)
                .value_name(options::CPU_LIST)
                .value_parser(CpuList::from_str)
                .action(ArgAction::Set)
                .overrides_with(options::CONFIGURE)
                .help("configure CPUs"),
        )
        .arg(
            Arg::new(options::DECONFIGURE)
                .short('g')
                .long(options::DECONFIGURE)
                .value_name(options::CPU_LIST)
                .value_parser(CpuList::from_str)
                .action(ArgAction::Set)
                .overrides_with(options::DECONFIGURE)
                .help("deconfigure CPUs"),
        )
        .arg(
            Arg::new(options::DISPATCH)
                .short('p')
                .long(options::DISPATCH)
                .value_name(options::MODE)
                .value_parser(EnumValueParser::<DispatchMode>::new())
                .action(ArgAction::Set)
                .overrides_with(options::DISPATCH)
                .help("set dispatching mode"),
        )
        .arg(
            Arg::new(options::RESCAN)
                .short('r')
                .long(options::RESCAN)
                .action(ArgAction::SetTrue)
                .overrides_with(options::RESCAN)
                .help("trigger rescan of CPUs"),
        )
        .group(
            ArgGroup::new("control-group")
                .args([
                    options::ENABLE,
                    options::DISABLE,
                    options::CONFIGURE,
                    options::DECONFIGURE,
                ])
                .multiple(false)
                .conflicts_with_all(["dispatch-group", "rescan-group"]),
        )
        .group(
            ArgGroup::new("dispatch-group")
                .args([options::DISPATCH])
                .multiple(false)
                .conflicts_with_all(["control-group", "rescan-group"]),
        )
        .group(
            ArgGroup::new("rescan-group")
                .args([options::RESCAN])
                .multiple(false)
                .conflicts_with_all(["control-group", "dispatch-group"]),
        )
        .after_help(
            "<cpu-list> is one or more elements separated by commas. \
             Each element is either a positive integer (e.g., 3), \
             or an inclusive range of positive integers (e.g., 0-5). \
             For example, 0,2,7,10-13 refers to CPUs whose addresses are: 0, 2, 7, 10, 11, 12, and 13.",
        )
}

#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
enum DispatchMode {
    Horizontal = 0,
    Vertical = 1,
}

impl fmt::Display for DispatchMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Horizontal => write!(f, "horizontal"),
            Self::Vertical => write!(f, "vertical"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CpuList(RangeInclusiveSet<usize>);

impl CpuList {
    /// A failure on one CPU must not stop the remaining ones, so failures are
    /// reported here and reflected in the exit code instead of being returned:
    /// returning one would let `uucore` print it a second time.
    fn run(&self, f: &mut dyn FnMut(usize) -> Result<(), ChCpuError>) {
        use std::ops::RangeInclusive;

        let mut success_occurred = false;
        let mut failure_occurred = false;
        let mut skipped = false;

        for cpu_index in self.0.iter().flat_map(RangeInclusive::to_owned) {
            match f(cpu_index) {
                Ok(()) => success_occurred = true,
                Err(err) => {
                    // a CPU that cannot be changed at all is not a hard failure
                    skipped |= matches!(
                        err,
                        ChCpuError::CpuNotHotPluggable(_) | ChCpuError::CpuNotConfigurable(_)
                    );
                    uucore::show!(err);
                    failure_occurred = true;
                }
            }
        }

        if failure_occurred && (success_occurred || skipped) {
            uucore::error::set_exit_code(64); // Partial success.
        }
    }
}

impl TryFrom<&[u8]> for CpuList {
    type Error = ChCpuError;

    fn try_from(bytes: &[u8]) -> Result<Self, Self::Error> {
        let set: RangeInclusiveSet<usize> = bytes
            .split(|&b| b == b',')
            .map(|element| {
                // Parsing: ...,element,...
                let mut iter = element.splitn(2, |&b| b == b'-').map(<[u8]>::trim_ascii);
                let first = iter.next();
                (first, iter.next())
            })
            .map(|(first, last)| {
                let first = first.ok_or(ChCpuError::EmptyCpuList)?;
                let first: usize = str::from_utf8(first)
                    .map_err(|_r| ChCpuError::CpuSpecNotPositiveInteger)?
                    .parse()
                    .map_err(|_r| ChCpuError::CpuSpecNotPositiveInteger)?;

                if let Some(last) = last {
                    // Parsing: ...,first-last,...
                    let last = str::from_utf8(last)
                        .map_err(|_r| ChCpuError::CpuSpecNotPositiveInteger)?
                        .parse()
                        .map_err(|_r| ChCpuError::CpuSpecNotPositiveInteger)?;

                    if first <= last {
                        Ok(first..=last)
                    } else {
                        Err(ChCpuError::CpuSpecFirstAfterLast)
                    }
                } else {
                    Ok(first..=first) // Parsing: ...,first,...
                }
            })
            .collect::<Result<_, _>>()?;

        if set.is_empty() {
            Err(ChCpuError::EmptyCpuList)
        } else {
            Ok(Self(set))
        }
    }
}

impl FromStr for CpuList {
    type Err = ChCpuError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::try_from(s.as_bytes())
    }
}

#[cfg(unix)]
fn enable_cpu(cpu_list: &CpuList, enable: bool) -> Result<(), ChCpuError> {
    let sysfs_cpu = sysfs::SysFSCpu::open()?;

    let mut enabled_cpu_list = sysfs_cpu.enabled_cpu_list().ok();

    cpu_list.run(&mut move |cpu_index| {
        sysfs_cpu.enable_cpu(enabled_cpu_list.as_mut(), cpu_index, enable)
    });

    Ok(())
}

#[cfg(not(unix))]
fn enable_cpu(_cpu_list: &CpuList, _enable: bool) -> Result<(), ChCpuError> {
    unimplemented!()
}

#[cfg(unix)]
fn configure_cpu(cpu_list: &CpuList, configure: bool) -> Result<(), ChCpuError> {
    let sysfs_cpu = sysfs::SysFSCpu::open()?;

    let enabled_cpu_list = sysfs_cpu.enabled_cpu_list().ok();

    cpu_list.run(&mut move |cpu_index| {
        sysfs_cpu.configure_cpu(enabled_cpu_list.as_ref(), cpu_index, configure)
    });

    Ok(())
}

#[cfg(not(unix))]
fn configure_cpu(_cpu_list: &CpuList, _configure: bool) -> Result<(), ChCpuError> {
    unimplemented!()
}

#[cfg(unix)]
fn set_dispatch_mode(dispatch_mode: DispatchMode) -> Result<(), ChCpuError> {
    sysfs::SysFSCpu::open()?.set_dispatch_mode(dispatch_mode)
}

#[cfg(not(unix))]
fn set_dispatch_mode(_dispatch_mode: DispatchMode) -> Result<(), ChCpuError> {
    unimplemented!()
}

#[cfg(unix)]
fn rescan_cpus() -> Result<(), ChCpuError> {
    sysfs::SysFSCpu::open()?.rescan_cpus()
}

#[cfg(not(unix))]
fn rescan_cpus() -> Result<(), ChCpuError> {
    unimplemented!()
}
