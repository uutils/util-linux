// This file is part of the uutils util-linux package.
//
// For the full copyright and license information, please view the LICENSE
// file that was distributed with this source code.

use uutests::new_ucmd;

#[test]
fn test_invalid_arg() {
    new_ucmd!().arg("--definitely-invalid").fails().code_is(1);
}

#[test]
fn test_report_mutually_exclusive_with_others() {
    new_ucmd!()
        .arg("--report")
        .arg("--getalignoff")
        .arg("/foo")
        .fails()
        .code_is(1)
        .stderr_contains("the argument '--report' cannot be used with '--getalignoff'");
}

#[cfg(target_os = "linux")]
mod linux {
    use regex::Regex;

    use uutests::new_ucmd;

    #[test]
    fn test_fails_on_first_error() {
        new_ucmd!()
            .arg("-v")
            .arg("--getalignoff")
            .arg("--getbsz")
            .arg("/dev/null")
            .fails()
            .code_is(1)
            .stdout_is("get alignment offset in bytes failed.\n")
            .stderr_is("blockdev: ioctl error on BLKALIGNOFF: Inappropriate ioctl for device\n");
    }

    #[test]
    fn test_failing_operation_verbose() {
        // A regular file refuses every block ioctl, so nothing is changed.
        let file = tempfile::NamedTempFile::new().unwrap();
        new_ucmd!()
            .args(&["-v", "--flushbufs"])
            .arg(file.path())
            .fails()
            .code_is(1)
            .stdout_is("flush buffers failed.\n")
            .stderr_is("blockdev: ioctl error on BLKFLSBUF: Inappropriate ioctl for device\n");
    }

    #[test]
    fn test_report_continues_on_errors_and_succeeds() {
        new_ucmd!()
            .arg("--report")
            .arg("/dev/null")
            .arg("/non/existing")
            .succeeds()
            .stderr_matches(
                &Regex::new(
                    "(?ms)ioctl error on /dev/null.*cannot open /non/existing: No such file or directory",
                )
                .unwrap(),
            );
    }

    #[test]
    fn test_open_error_names_the_device() {
        new_ucmd!()
            .args(&["--getsize64", "/non/existing"])
            .fails()
            .code_is(1)
            .stderr_is("blockdev: cannot open /non/existing: No such file or directory\n");
    }

    #[test]
    fn test_getsz_error() {
        new_ucmd!()
            .args(&["--getsz", "/dev/null"])
            .fails()
            .code_is(1)
            .stderr_is("blockdev: could not get device size\n");
    }

    #[test]
    fn test_getsz_error_verbose() {
        new_ucmd!()
            .args(&["-v", "--getsz", "/dev/null"])
            .fails()
            .code_is(1)
            .no_stdout()
            .stderr_is("blockdev: could not get device size\n");
    }
}

#[cfg(not(target_os = "linux"))]
mod non_linux {
    use uutests::new_ucmd;

    #[test]
    fn test_fails_on_unsupported_platforms() {
        new_ucmd!()
            .arg("--report")
            .arg("/dev/null")
            .fails()
            .code_is(1)
            .stderr_is("blockdev: `blockdev` is available only on Linux.\n");
    }
}
