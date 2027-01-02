// This file is part of the uutils util-linux package.
//
// For the full copyright and license information, please view the LICENSE
// file that was distributed with this source code.

use std::error::Error;
use uucore::error::UError;

#[derive(Debug)]
pub enum LsBlkError {
    FileNotFound(String),
}

impl Error for LsBlkError {}

impl std::fmt::Display for LsBlkError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LsBlkError::FileNotFound(s) => write!(f, "Invalid file at: {}", s),
        }
    }
}

impl UError for LsBlkError {
    fn code(&self) -> i32 {
        match self {
            LsBlkError::FileNotFound(_) => 1,
        }
    }
}
