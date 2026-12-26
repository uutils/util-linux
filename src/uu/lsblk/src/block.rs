// This file is part of the uutils util-linux package.
//
// For the full copyright and license information, please view the LICENSE
// file that was distributed with this source code.

use std::cmp::Ordering;
use std::ffi::OsString;

#[derive(Debug, PartialEq, Eq)]
pub struct Block {
    name: String,
    mountpoint: OsString,
    major: u8,
    minor: u8,
    read_only: bool,
    removable_device: bool,
    size: usize,
    block_type: BlockType,
    fs_type: String,
    sector_size: u16,
}

impl Block {
    pub fn new(name: impl Into<String>, major: u8, minor: u8, block_type: BlockType) -> Self {
        Self {
            major,
            minor,
            block_type,
            name: name.into(),
            mountpoint: OsString::from(""),
            removable_device: false,
            size: 0,
            read_only: false,
            sector_size: 0,
            fs_type: String::new(),
        }
    }

    pub fn name(&self) -> &str {
        self.name.as_str()
    }

    pub fn mountpoint(&self) -> OsString {
        self.mountpoint.clone()
    }

    pub fn major(&self) -> u8 {
        self.major
    }

    pub fn minor(&self) -> u8 {
        self.minor
    }

    pub fn fs_type(&self) -> String {
        self.fs_type.clone()
    }

    pub fn is_read_only(&self) -> bool {
        self.read_only
    }

    pub fn is_removable(&self) -> bool {
        self.removable_device
    }

    pub fn size(&self) -> usize {
        self.size
    }

    pub fn block_type(&self) -> BlockType {
        self.block_type
    }

    pub fn sector_size(&self) -> u16 {
        self.sector_size
    }

    pub fn set_name(&mut self, name: impl Into<String>) {
        self.name = name.into();
    }

    pub fn set_mountpoint(&mut self, mountpoint: OsString) {
        self.mountpoint = mountpoint;
    }

    pub fn set_major(&mut self, major: u8) {
        self.major = major;
    }

    pub fn set_minor(&mut self, minor: u8) {
        self.minor = minor;
    }

    pub fn set_read_only(&mut self, read_only: bool) {
        self.read_only = read_only;
    }

    pub fn set_removable_device(&mut self, removable_device: bool) {
        self.removable_device = removable_device;
    }

    pub fn set_size(&mut self, size: usize) {
        self.size = size;
    }

    pub fn set_block_type(&mut self, block_type: BlockType) {
        self.block_type = block_type;
    }

    pub fn set_sector_size(&mut self, sector_size: u16) {
        self.sector_size = sector_size;
    }

    pub fn set_fs_type(&mut self, fs_type: String) {
        self.fs_type = fs_type;
    }

    pub fn humanize_size(&self) -> String {
        // Since the logical sector size is 512, the factor is 2
        let total_sectors: f64 = self.size as f64 / 2.0;

        let mb = total_sectors / 1024.0;
        if mb < 1024.0 {
            return format!("{mb:.1}M");
        }

        let gb = total_sectors / 1024.0_f64.powf(2.0);
        if gb < 1024.0 {
            return format!("{gb:.1}G");
        }

        let tb = total_sectors / 1024.0_f64.powf(3.0);
        if tb < 1024.0 {
            return format!("{tb:.1}T");
        }

        total_sectors.to_string()
    }
}

impl Ord for Block {
    fn cmp(&self, other: &Self) -> Ordering {
        self.major
            .cmp(&other.major)
            .then(self.minor.cmp(&other.minor))
    }
}

impl PartialOrd for Block {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl std::fmt::Display for Block {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.name)
    }
}

impl From<Block> for String {
    fn from(val: Block) -> Self {
        val.name
    }
}

#[derive(Debug, Clone, Copy, PartialOrd, PartialEq, Eq)]
pub enum BlockType {
    Disk,
    Partition,
}

impl std::fmt::Display for BlockType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Disk => f.write_str("disk"),
            Self::Partition => f.write_str("part"),
        }
    }
}

impl From<BlockType> for String {
    fn from(value: BlockType) -> String {
        match value {
            BlockType::Disk => String::from("disk"),
            BlockType::Partition => String::from("part"),
        }
    }
}
