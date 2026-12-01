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
fn test_fs_devno_of_root() {
    // the device number of the topmost mount on `/`, as in mountinfo
    let mountinfo = std::fs::read_to_string("/proc/self/mountinfo").unwrap();
    let devno = mountinfo
        .lines()
        .rev()
        .find_map(|line| {
            let fields: Vec<&str> = line.split(' ').collect();
            (fields[4] == "/").then(|| fields[2].to_string())
        })
        .unwrap();
    for flag in ["-d", "--fs-devno"] {
        new_ucmd!()
            .args(&[flag, "/"])
            .succeeds()
            .stdout_is(format!("{devno}\n"));
    }
}

#[test]
#[cfg(unix)]
fn test_fs_devno_not_a_mountpoint() {
    let (at, mut ucmd) = at_and_ucmd!();
    at.mkdir("dir");
    ucmd.args(&["-d", &at.plus_as_string("dir")])
        .fails()
        .code_is(32)
        .stdout_is(format!(
            "{} is not a mountpoint\n",
            at.plus_as_string("dir")
        ));
}

#[test]
#[cfg(unix)]
fn test_devno_not_a_block_device() {
    for flag in ["-x", "--devno"] {
        new_ucmd!()
            .args(&[flag, "/dev/null"])
            .fails()
            .code_is(32)
            .no_stdout()
            .stderr_is("mountpoint: /dev/null: not a block device\n");
    }
    new_ucmd!()
        .args(&["-x", "does-not-exist"])
        .fails()
        .code_is(1)
        .stderr_contains("does-not-exist: No such file or directory");
}

#[test]
#[cfg(unix)]
fn test_quiet_with_devno_flags() {
    let (at, mut ucmd) = at_and_ucmd!();
    at.mkdir("dir");
    ucmd.args(&["-q", "-d", &at.plus_as_string("dir")])
        .fails()
        .code_is(32)
        .no_output();
    new_ucmd!()
        .args(&["-q", "-x", "/dev/null"])
        .fails()
        .code_is(32)
        .no_output();
    new_ucmd!()
        .args(&["-q", "-x", "does-not-exist"])
        .fails()
        .code_is(1)
        .no_output();
}
