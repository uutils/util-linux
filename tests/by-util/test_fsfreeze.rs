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
fn test_help_does_not_advertise_repeated_mountpoint() {
    new_ucmd!()
        .arg("--help")
        .succeeds()
        .stdout_contains("<MOUNTPOINT>")
        .stdout_does_not_contain("[mountpoint]");
}

#[cfg(target_os = "linux")]
mod linux {

    use uutests::new_ucmd;

    #[test]
    fn test_operations_mutually_exclusive() {
        for args in [vec!["-f", "-u"], vec!["--freeze", "--unfreeze", "/foo"]] {
            new_ucmd!()
                .args(&args)
                .fails()
                .code_is(1)
                .stderr_only("fsfreeze: mutually exclusive arguments: --freeze --unfreeze\n");
        }
    }

    #[test]
    fn test_missing_operation_or_operand() {
        new_ucmd!()
            .fails()
            .code_is(1)
            .stderr_only("fsfreeze: neither --freeze or --unfreeze specified\n");
        new_ucmd!()
            .arg("/tmp")
            .fails()
            .code_is(1)
            .stderr_only("fsfreeze: neither --freeze or --unfreeze specified\n");
        new_ucmd!()
            .arg("-f")
            .fails()
            .code_is(1)
            .stderr_only("fsfreeze: no filename specified\n");
        new_ucmd!()
            .args(&["-u", "/tmp", "/tmp"])
            .fails()
            .code_is(1)
            .stderr_only(
                "fsfreeze: unexpected number of arguments\nTry 'fsfreeze --help' for more information.\n",
            );
    }

    #[test]
    fn test_failing_ioctl_exits_1() {
        // Thawing a filesystem that is not frozen is harmless.
        let dir = tempfile::tempdir().unwrap();
        new_ucmd!()
            .arg("--unfreeze")
            .arg(dir.path())
            .fails()
            .code_is(1)
            .no_stdout()
            .stderr_contains(": unfreeze failed: ");
    }

    #[test]
    fn test_fails_on_non_existing_path() {
        for option in ["-u", "-f", "-u -u"] {
            new_ucmd!()
                .args(&option.split(' ').collect::<Vec<_>>())
                .arg("/non/existing")
                .fails()
                .code_is(1)
                .stderr_only("fsfreeze: cannot open /non/existing: No such file or directory\n");
        }
    }

    #[test]
    fn test_fails_on_non_directory() {
        new_ucmd!()
            .arg("--unfreeze")
            .arg("/dev/null")
            .fails()
            .code_is(1)
            .stderr_only("fsfreeze: /dev/null: is not a directory\n");
    }
}

#[cfg(not(target_os = "linux"))]
mod non_linux {
    use uutests::new_ucmd;

    #[test]
    fn test_fails_on_unsupported_platforms() {
        new_ucmd!()
            .arg("--unfreeze")
            .arg("/non/existing")
            .fails()
            .code_is(1)
            .stderr_is("fsfreeze: `fsfreeze` is available only on Linux.\n");
    }
}
