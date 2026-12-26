// This file is part of the uutils util-linux package.
//
// For the full copyright and license information, please view the LICENSE
// file that was distributed with this source code.

pub mod block;
pub mod error;
pub mod mount_info;
pub mod tree;

use std::ffi::{OsStr, OsString};
use std::fs::{read_dir, DirEntry, OpenOptions};
use std::io::Read;
use std::path::{Path, PathBuf};

use clap::{crate_version, Arg, ArgMatches, Command};
use uucore::{error::UResult, format_usage};

use crate::block::{Block, BlockType};
use crate::error::LsBlkError;
use crate::mount_info::MountInfo;
use crate::tree::{BlockTree, ColumnName};

const ABOUT: &str = "List information about block devices.";
const USAGE: &str = "{} [options] [<device> ...]";
const DEV_PATH: &str = "/sys/dev/block";
const MOUNTINFO_PATH: &str = "/proc/self/mountinfo";
const SWAPS_PATH: &str = "/proc/swaps";

#[derive(Debug)]
struct LsBlkOptions {
    output_list: Vec<ColumnName>,
}

#[uucore::main]
pub fn uumain(args: impl uucore::Args) -> UResult<()> {
    let matches = uu_app().try_get_matches_from(args)?;
    let options = parse_options(&matches)?;

    let mount_info = MountInfo::parse_mountinfo(&OsString::from(MOUNTINFO_PATH));
    let swaps = MountInfo::parse_swaps(&OsString::from(SWAPS_PATH));
    let mut _blocks = read_block_devices(OsStr::new(DEV_PATH)).unwrap();

    // Updating mounting point for each block
    for block in &mut _blocks {
        if let Some(mi) = mount_info
            .iter()
            .find(|x: &&MountInfo| x.majmin() == format!("{}:{}", block.major(), block.minor()))
        {
            block.set_mountpoint(mi.mount_point());
            block.set_fs_type(mi.fs_type());
            continue;
        }

        if swaps.contains(&OsString::from(format!("/dev/{}", block.name()))) {
            block.set_mountpoint(OsString::from("[SWAP]"));
            block.set_fs_type(String::from("swap"));
        }
    }

    // Summarize size
    calculate_size_by_disk(&mut _blocks);

    // Sort by major, then minor
    _blocks.sort();

    let tree = BlockTree::build_tree_from_vec(_blocks);

    tree.traverse(&options.output_list);

    Ok(())
}

fn parse_options(matches: &ArgMatches) -> UResult<LsBlkOptions> {
    let output_list: Vec<String> = matches
        .get_many::<String>("output")
        .unwrap()
        .cloned()
        .collect();

    Ok(LsBlkOptions {
        output_list: output_list
            .into_iter()
            .map(|x| x.into())
            .filter(|x| *x != ColumnName::Unknown)
            .collect(),
    })
}

fn read_block_devices(path: &OsStr) -> UResult<Vec<Block>> {
    let mut devices: Vec<Block> = Vec::new();

    if let Ok(blocks) = read_dir(path) {
        for block_entry in blocks.into_iter().flatten() {
            let block_id = parse_major_minor(&block_entry);
            if let Ok((devname, devtype)) = parse_block_name_and_type(&block_entry) {
                let bt = if devtype == "disk" {
                    BlockType::Disk
                } else {
                    BlockType::Partition
                };

                let mut block = Block::new(devname, block_id.0, block_id.1, bt);

                let block_size = parse_block_size(&block_entry);
                let sector_size = parse_logical_sector_size(&block_entry);

                block.set_size(block_size);
                block.set_sector_size(sector_size);

                devices.push(block);
            }
        }
    }

    Ok(devices)
}

fn calculate_size_by_disk(blocks: &mut [Block]) {
    for i in 0..blocks.len() {
        if blocks[i].block_type() == BlockType::Disk {
            let major = blocks[i].major();
            let partitions: Vec<usize> = blocks
                .iter()
                .filter(|x| x.block_type() == BlockType::Partition && x.major() == major)
                .map(|x| x.size())
                .collect();

            blocks[i].set_size(partitions.iter().sum());
        }
    }
}

fn parse_block_name_and_type(entry: &DirEntry) -> UResult<(String, String)> {
    let uevent_path = Path::new(&entry.path()).join("uevent");
    let mut devname = String::new();
    let mut devtype = String::new();

    match read_file(&uevent_path) {
        Err(_) => Err(Box::new(LsBlkError::FileNotFound(
            "Unable to read file".to_string(),
        ))),
        Ok(contents) => {
            let lines = contents.lines();

            for line in lines {
                let mut it = line.trim().split("=");
                let (key, value) = (it.next().unwrap(), it.next().unwrap());

                if key == "DEVNAME" {
                    devname = value.to_string();
                } else if key == "DEVTYPE" {
                    devtype = value.to_string();
                }
            }

            Ok((devname, devtype))
        }
    }
}

fn parse_logical_sector_size(entry: &DirEntry) -> u16 {
    let block_size_path = Path::new(&entry.path()).join("queue/logical_block_size");
    if let Ok(contents) = read_file(&block_size_path) {
        contents.trim().parse::<u16>().unwrap()
    } else {
        0
    }
}

/// Retrieves the size of the block in bytes
fn parse_block_size(entry: &DirEntry) -> usize {
    let size_path = Path::new(&entry.path()).join("size");
    if let Ok(contents) = read_file(&size_path) {
        contents.trim().parse::<usize>().unwrap()
    } else {
        0
    }
}

/// Retrieves the major and minor IDs, respectivelly, of the block
fn parse_major_minor(entry: &DirEntry) -> (u8, u8) {
    let mut ret: (u8, u8) = (0, 0);
    if let Some(fname) = entry.file_name().to_str() {
        let values = fname.split(":").collect::<Vec<&str>>();

        let (maj, min) = (values[0], values[1]);

        if let Ok(v) = maj.parse::<u8>() {
            ret.0 = v;
        }

        if let Ok(v) = min.parse::<u8>() {
            ret.1 = v;
        }
    }

    ret
}

fn read_file(path: &PathBuf) -> UResult<String> {
    if let Ok(mut file_handler) = OpenOptions::new().read(true).write(false).open(path) {
        let mut buf: String = String::new();

        file_handler.read_to_string(&mut buf).unwrap();
        Ok(buf)
    } else {
        Err(Box::new(LsBlkError::FileNotFound(
            "Unable to read file".to_string(),
        )))
    }
}

pub fn uu_app() -> Command {
    Command::new(uucore::util_name())
        .version(crate_version!())
        .about(ABOUT)
        .override_usage(format_usage(USAGE))
        .infer_long_args(true)
        .arg(
            Arg::new("output")
                .short('o')
                .help("Specify which columns to print")
                .num_args(1..)
                .default_values([
                    ColumnName::Name,
                    ColumnName::MajMin,
                    ColumnName::Rm,
                    ColumnName::Size,
                    ColumnName::Ro,
                    ColumnName::Type,
                    ColumnName::Mountpoints,
                ]),
        )
}
