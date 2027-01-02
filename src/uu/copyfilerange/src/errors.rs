// This file is part of the uutils util-linux package.
//
// For the full copyright and license information, please view the LICENSE
// file that was distributed with this source code.

use std::{io, path::PathBuf};

use uucore::error::{strip_errno, UError};

#[derive(Debug, thiserror::Error)]
pub enum CopyFileRangeError {
    #[error("cannot open source {}: {}", .path.display(), strip_errno(.source))]
    OpenSource { path: PathBuf, source: io::Error },

    #[error("cannot open destination {}: {}", .path.display(), strip_errno(.source))]
    OpenDestination { path: PathBuf, source: io::Error },

    #[error("cannot open range file {}: {}", .path.display(), strip_errno(.source))]
    OpenRangeFile { path: PathBuf, source: io::Error },

    #[error("cannot read range file {}: {}", .path.display(), strip_errno(.source))]
    ReadRangeFile { path: PathBuf, source: io::Error },

    #[error("Empty line in range file {} is not allowed", .path.display())]
    EmptyLine { path: PathBuf },

    #[error("invalid range format: {0}")]
    InvalidRange(String),

    #[error("cannot stat {}: {}", .path.display(), strip_errno(.source))]
    Stat { path: PathBuf, source: io::Error },

    #[error("{} offset {offset} is beyond file size of {size}", .path.display())]
    OffsetBeyondEnd {
        path: PathBuf,
        offset: i64,
        size: i64,
    },

    #[error(
        "failed to copy range {src_offset}:{dst_offset}:{length} from {} to {} with {remaining} remaining: {}",
        .src_path.display(), .dst_path.display(), strip_errno(.source)
    )]
    CopyFailed {
        src_path: PathBuf,
        dst_path: PathBuf,
        src_offset: i64,
        dst_offset: i64,
        length: i64,
        remaining: i64,
        source: io::Error,
    },

    #[error("write error: {}", strip_errno(.0))]
    WriteOutput(#[source] io::Error),
}

// util-linux exits with 1 for every error, which is the default of `UError`.
impl UError for CopyFileRangeError {}
