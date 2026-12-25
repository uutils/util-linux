// This file is part of the uutils util-linux package.
//
// For the full copyright and license information, please view the LICENSE
// file that was distributed with this source code.

use nix::errno::Errno;
use nix::unistd::{Gid, Uid};
use std::io::Error as IOError;

#[derive(Debug, thiserror::Error)]
pub enum RunuserError {
    #[error("Failed to set Uid to {0}: {1}")]
    SetUidFailed(Uid, Errno),
    #[error("Failed to set Gid to {0}: {1}")]
    SetGidFailed(Gid, Errno),
    #[error("Failed to set group {0}: {1}")]
    SetWholeGroupFailed(String, Errno),
    #[error("Failed to set supp Gids: {0}")]
    SetSuppGroupsFailed(Errno),
    #[error("command was not found")]
    CommandNotFound,
    #[error("Failed to spawn for process: {0}")]
    ProcessSpawnFailed(IOError),
    #[error("Failed to wait for process: {0}")]
    ProcessWaitFailed(IOError),
    #[error("Incorrect usage")]
    IncorrectUsage,
    #[error("Failed to get supp group info for {0}: {1}")]
    SuppGroupRetrievalFailed(String, Errno),
    #[error("Supp group {0} doesn't exist")]
    NoSuchSuppGroup(String),
    #[error("Failed to get group info for {0}: {1}")]
    GroupRetrievalFailed(String, Errno),
    #[error("Group {0} doesn't exist")]
    NoSuchGroup(String),
    #[error("Failed to get user info for {0}: {1}")]
    UserRetrievalFailed(String, Errno),
    #[error("User {0} doesn't exist")]
    NoSuchUser(String),
}

impl uucore::error::UError for RunuserError {
    fn code(&self) -> i32 {
        match self {
            Self::CommandNotFound => 127,
            Self::ProcessSpawnFailed(_) | Self::ProcessWaitFailed(_) => 126,
            _ => 1,
        }
    }
}
