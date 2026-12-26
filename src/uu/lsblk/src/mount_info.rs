// This file is part of the uutils util-linux package.
//
// For the full copyright and license information, please view the LICENSE
// file that was distributed with this source code.

use std::{ffi::OsString, path::Path};

use crate::read_file;

#[derive(Debug)]
pub enum MountOption {
    DirSync,
    LazyTime,
    MandatoryLock,
    NoAccessTime,
    NoDevices,
    NoDirAccessTime,
    NoExecution,
    NoSUID,
    ReadOnly,
    ReadWrite,
    RecursiveBind,
    RelativeTime,
    Silent,
    StrictAcessTime,
    Sync,
    NoSymbolicFollow,
    Unknown,
}

#[derive(Debug)]
pub struct MountInfo {
    major_minor: String,
    mountpoint: OsString,
    mount_options: Vec<MountOption>,
    fstype: String,
    mount_source: OsString,
    // TODO: root: OsString,
    // TODO: optional_fields: String,
    // TODO: super options: per-superblock options
}

impl From<String> for MountOption {
    fn from(val: String) -> Self {
        match val.as_str() {
            "noatime" => MountOption::NoAccessTime,
            "nodev" => MountOption::NoDevices,
            "nodiratime" => MountOption::NoDirAccessTime,
            "noexec" => MountOption::NoExecution,
            "nosuid" => MountOption::NoSUID,
            "ro" => MountOption::ReadOnly,
            "strictatime" => MountOption::StrictAcessTime,
            "relatime" => MountOption::RelativeTime,
            "nosymfollow" => MountOption::NoSymbolicFollow,
            "rw" => MountOption::ReadWrite,
            _ => MountOption::Unknown,
        }
    }
}

impl MountInfo {
    pub fn new(
        major_minor: String,
        mountpoint: OsString,
        fstype: String,
        mount_source: OsString,
    ) -> Self {
        Self {
            major_minor,
            mountpoint,
            mount_options: Vec::new(),
            fstype,
            mount_source,
        }
    }

    pub fn set_mount_options(&mut self, options: Vec<String>) {
        self.mount_options = options.into_iter().map(|x| x.into()).collect();
    }

    pub fn majmin(&self) -> String {
        self.major_minor.clone()
    }

    pub fn mount_point(&self) -> OsString {
        self.mountpoint.clone()
    }

    pub fn fs_type(&self) -> String {
        self.fstype.clone()
    }

    pub fn mount_source(&self) -> OsString {
        self.mount_source.clone()
    }

    pub fn parse_mountinfo(mountinfo_path: &OsString) -> Vec<MountInfo> {
        let mut ret = Vec::new();
        if let Ok(contents) = read_file(&Path::new(mountinfo_path).to_path_buf()) {
            for line in contents.lines() {
                let fields = line
                    .split(" ")
                    .map(|x| x.to_string())
                    .collect::<Vec<String>>();

                let mi = MountInfo::new(
                    fields[2].to_string(),
                    OsString::from(fields[4].clone()),
                    fields[8].to_string(),
                    OsString::from(fields[9].clone()),
                );

                ret.push(mi)
            }
        }

        ret
    }

    pub fn parse_swaps(swaps_path: &OsString) -> Vec<OsString> {
        let mut ret = Vec::new();

        if let Ok(contents) = read_file(&Path::new(swaps_path).to_path_buf()) {
            // Skipping header
            for line in contents.lines().skip(1) {
                ret.push(OsString::from(
                    line.trim().split(" ").collect::<Vec<&str>>()[0],
                ));
            }
        }

        ret
    }
}
