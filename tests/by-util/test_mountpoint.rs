// This file is part of the uutils util-linux package.
//
// For the full copyright and license information, please view the LICENSE
// file that was distributed with this source code.

use uutests::{at_and_ucmd, new_ucmd};

#[test]
fn test_invalid_arg() {
    new_ucmd!().arg("--definitely-invalid").fails().code_is(1);
}

#[test]
fn test_help_usage() {
    let stdout = new_ucmd!()
        .arg("--help")
        .succeeds()
        .stdout_str()
        .to_string();
    let usage_lines: Vec<_> = stdout
        .split("\n\n")
        .find(|block| block.starts_with("Usage: "))
        .unwrap()
        .lines()
        .collect();
    assert_eq!(usage_lines.len(), 2, "usage: {usage_lines:?}");
    assert!(
        usage_lines[0].ends_with("mountpoint [-d|-q] directory|file"),
        "usage: {:?}",
        usage_lines[0]
    );
    assert!(
        usage_lines[1].ends_with("mountpoint -x device"),
        "usage: {:?}",
        usage_lines[1]
    );
}

#[test]
#[cfg(unix)]
fn test_root_is_a_mountpoint() {
    new_ucmd!()
        .arg("/")
        .succeeds()
        .stdout_is("/ is a mountpoint\n");
}

#[test]
#[cfg(unix)]
fn test_directory_is_not_a_mountpoint() {
    let (at, mut ucmd) = at_and_ucmd!();
    at.mkdir("dir");
    ucmd.arg(at.plus_as_string("dir"))
        .fails()
        .code_is(32)
        .stdout_is(format!(
            "{} is not a mountpoint\n",
            at.plus_as_string("dir")
        ));
}

#[test]
#[cfg(unix)]
fn test_regular_file_is_not_a_mountpoint() {
    let (at, mut ucmd) = at_and_ucmd!();
    at.touch("file");
    ucmd.arg(at.plus_as_string("file"))
        .fails()
        .code_is(32)
        .stdout_is(format!(
            "{} is not a mountpoint\n",
            at.plus_as_string("file")
        ));
}

#[test]
#[cfg(unix)]
fn test_nonexistent_path() {
    new_ucmd!()
        .arg("does-not-exist")
        .fails()
        .code_is(1)
        .stderr_contains("does-not-exist: No such file or directory");
}

#[test]
#[cfg(target_os = "linux")]
fn test_proc_is_a_mountpoint() {
    new_ucmd!()
        .arg("/proc/")
        .succeeds()
        .stdout_is("/proc/ is a mountpoint\n");
}

#[test]
#[cfg(unix)]
fn test_quiet_mountpoint() {
    for flag in ["-q", "--quiet"] {
        new_ucmd!().args(&[flag, "/"]).succeeds().no_output();
    }
}

#[test]
#[cfg(unix)]
fn test_quiet_not_a_mountpoint() {
    let (at, mut ucmd) = at_and_ucmd!();
    at.mkdir("dir");
    ucmd.args(&["-q", &at.plus_as_string("dir")])
        .fails()
        .code_is(32)
        .no_output();
}

#[test]
#[cfg(unix)]
fn test_quiet_nonexistent_path() {
    new_ucmd!()
        .args(&["-q", "does-not-exist"])
        .fails()
        .code_is(1)
        .no_output();
}

#[test]
#[cfg(target_os = "linux")]
fn test_nofollow_judges_the_symlink_itself() {
    let (at, mut ucmd) = at_and_ucmd!();
    at.symlink_dir("/", "link");
    // Without --nofollow the link is the root directory.
    new_ucmd!()
        .arg(at.plus_as_string("link"))
        .succeeds()
        .stdout_contains("is a mountpoint");
    ucmd.args(&["--nofollow", &at.plus_as_string("link")])
        .fails()
        .code_is(32)
        .stdout_contains("is not a mountpoint");
}

#[test]
#[cfg(target_os = "linux")]
fn test_nofollow_keeps_real_mountpoints_and_missing_paths() {
    new_ucmd!()
        .args(&["--nofollow", "/"])
        .succeeds()
        .stdout_is("/ is a mountpoint\n");
    new_ucmd!()
        .args(&["--nofollow", "/non/existing"])
        .fails()
        .code_is(1);
}
