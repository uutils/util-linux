// This file is part of the uutils util-linux package.
//
// For the full copyright and license information, please view the LICENSE
// file that was distributed with this source code.

use std::env;

pub const TESTS_BINARY: &str = env!("CARGO_BIN_EXE_util-linux");

// Use the ctor attribute to run this function before any tests
#[ctor::ctor(unsafe)]
fn init() {
    unsafe {
        // Necessary for uutests to be able to find the binary
        std::env::set_var("UUTESTS_BINARY_PATH", TESTS_BINARY);
    }
}
#[cfg(feature = "lscpu")]
#[path = "by-util/test_lscpu.rs"]
mod test_lscpu;

#[cfg(feature = "lsmem")]
#[path = "by-util/test_lsmem.rs"]
mod test_lsmem;

#[cfg(feature = "lslocks")]
#[path = "by-util/test_lslocks.rs"]
mod test_lslocks;

#[cfg(feature = "lsns")]
#[path = "by-util/test_lsns.rs"]
mod test_lsns;

#[cfg(feature = "mesg")]
#[path = "by-util/test_mesg.rs"]
mod test_mesg;

#[cfg(feature = "mountpoint")]
#[path = "by-util/test_mountpoint.rs"]
mod test_mountpoint;

#[cfg(feature = "nologin")]
#[path = "by-util/test_nologin.rs"]
mod test_nologin;

#[cfg(feature = "blockdev")]
#[path = "by-util/test_blockdev.rs"]
mod test_blockdev;

#[cfg(feature = "cal")]
#[path = "by-util/test_cal.rs"]
mod test_cal;

#[cfg(feature = "ctrlaltdel")]
#[path = "by-util/test_ctrlaltdel.rs"]
mod test_ctrlaltdel;

#[cfg(feature = "renice")]
#[path = "by-util/test_renice.rs"]
mod test_renice;

#[cfg(feature = "rev")]
#[path = "by-util/test_rev.rs"]
mod test_rev;

#[cfg(feature = "setpgid")]
#[path = "by-util/test_setpgid.rs"]
mod test_setpgid;

#[cfg(feature = "setsid")]
#[path = "by-util/test_setsid.rs"]
mod test_setsid;

#[cfg(feature = "last")]
#[path = "by-util/test_last.rs"]
mod test_last;

#[cfg(feature = "dmesg")]
#[path = "by-util/test_dmesg.rs"]
mod test_dmesg;

#[cfg(feature = "fsfreeze")]
#[path = "by-util/test_fsfreeze.rs"]
mod test_fsfreeze;

#[cfg(feature = "hexdump")]
#[path = "by-util/test_hexdump.rs"]
mod test_hexdump;

#[cfg(feature = "mcookie")]
#[path = "by-util/test_mcookie.rs"]
mod test_mcookie;

#[cfg(feature = "uuidgen")]
#[path = "by-util/test_uuidgen.rs"]
mod test_uuidgen;

#[cfg(feature = "chcpu")]
#[path = "by-util/test_chcpu.rs"]
mod test_chcpu;

#[cfg(feature = "rename")]
#[path = "by-util/test_rename.rs"]
mod test_rename;

#[test]
fn test_list() {
    let out = std::process::Command::new(TESTS_BINARY)
        .arg("--list")
        .output()
        .unwrap();
    assert!(out.status.success());
    let stdout = String::from_utf8(out.stdout).unwrap();
    let lines: Vec<&str> = stdout.lines().collect();
    assert!(!lines.is_empty());
    // Can be replaced with lines.is_sorted() starting with Rust 1.82.
    assert!(lines.windows(2).all(|w| w[0] <= w[1]));
    // Spot-check a few utilities, if they are built in.
    if cfg!(feature = "rev") {
        assert!(lines.contains(&"rev"));
    }
    if cfg!(feature = "dmesg") {
        assert!(lines.contains(&"dmesg"));
    }
}

/// Runs `rev` through a symlink to the multicall binary, invoked by path, and
/// checks the program name it reports. The multicall binary passes argv[0]
/// through unchanged, and uucore derives `util_name()` from it; that name is
/// the prefix of error messages and the first word of `--version`. This pins
/// down how a directory in argv[0] is shown to the user.
#[cfg(all(unix, feature = "rev"))]
#[test]
fn test_util_name_via_symlink_by_path() {
    use std::os::unix::fs::symlink;
    use std::process::Command;

    let dir = tempfile::tempdir().unwrap();
    let link = dir.path().join("rev");
    symlink(TESTS_BINARY, &link).unwrap();
    // uucore 0.2.2 uses argv[0] verbatim, including the directory.
    let name = link.to_str().unwrap();

    let output = Command::new(&link).arg("--version").output().unwrap();
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(output.status.success());
    assert!(
        stdout.starts_with(&format!("{name} ")),
        "stdout: {stdout:?}"
    );

    let missing = dir.path().join("missing");
    let output = Command::new(&link).arg(&missing).output().unwrap();
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(
        stderr.starts_with(&format!("{name}: cannot open {}: ", missing.display())),
        "stderr: {stderr:?}"
    );
}
