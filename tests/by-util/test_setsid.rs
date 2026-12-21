// This file is part of the uutils util-linux package.
//
// For the full copyright and license information, please view the LICENSE
// file that was distributed with this source code.

#[cfg(target_family = "unix")]
mod unix {
    use std::fs;
    use uutests::new_ucmd;
    use uutests::util::get_tests_binary;
    use uutests::util::UCommand;

    #[test]
    fn test_invalid_arg() {
        new_ucmd!().arg("--definitely-invalid").fails().code_is(1);

        new_ucmd!()
            .arg("-f")
            .fails()
            .code_is(1)
            .stderr_is("setsid: no command specified\n");
    }

    #[test]
    fn fork_isolates_child_exit_code() {
        new_ucmd!()
            .arg("-f")
            .arg("/usr/bin/false")
            .succeeds()
            .no_output();
    }

    #[test]
    fn non_fork_returns_child_exit_code() {
        new_ucmd!()
            .arg("/usr/bin/false")
            .fails()
            .code_is(1)
            .no_output();
    }

    #[test]
    fn fork_wait_returns_child_exit_code() {
        new_ucmd!()
            .arg("-f")
            .arg("-w")
            .arg("/usr/bin/false")
            .fails()
            .code_is(1)
            .no_output();
    }

    #[test]
    fn long_options() {
        new_ucmd!()
            .args(&["--fork", "--wait", "/usr/bin/false"])
            .fails()
            .code_is(1)
            .no_output();
        new_ucmd!()
            .args(&["--wait", "/usr/bin/true"])
            .succeeds()
            .no_output();
    }

    #[test]
    fn non_fork_returns_not_found_error() {
        new_ucmd!()
        .arg("/usr/bin/this-tool-does-not-exist-hopefully")
        .fails()
        .code_is(127)
        .stderr_is("setsid: failed to execute /usr/bin/this-tool-does-not-exist-hopefully: No such file or directory\n");
    }

    #[test]
    fn non_fork_on_non_executable_returns_permission_denied_error() {
        new_ucmd!()
            .arg("/etc/passwd")
            .fails()
            .code_is(126)
            .stderr_is("setsid: failed to execute /etc/passwd: Permission denied\n");
    }

    #[test]
    fn non_fork_returns_exec_error_exit_code() {
        // Any exec failure other than ENOENT must be reported as 126, like
        // util-linux' errexec(). Use a regular file as a path component to
        // trigger ENOTDIR without relying on system paths.
        let temp_dir = tempfile::tempdir().unwrap();
        let file = temp_dir.path().join("not-a-directory");
        fs::write(&file, b"").unwrap();
        let path = file.join("child");

        new_ucmd!()
            .arg(path.as_os_str())
            .fails()
            .code_is(126)
            .stderr_is(format!(
                "setsid: failed to execute {}: Not a directory\n",
                path.display()
            ));
    }

    #[test]
    fn fork_wait_returns_exec_error_exit_code() {
        let temp_dir = tempfile::tempdir().unwrap();
        let file = temp_dir.path().join("not-a-directory");
        fs::write(&file, b"").unwrap();
        let path = file.join("child");

        new_ucmd!()
            .args(&["-f", "-w"])
            .arg(path.as_os_str())
            .fails()
            .code_is(126)
            .stderr_is(format!(
                "setsid: failed to execute {}: Not a directory\n",
                path.display()
            ));
    }

    #[test]
    fn fork_wait_returns_signal_exit_code() {
        // A child killed by a signal must not make setsid panic. Use the
        // shell's exit status convention: 128 + signal number.
        let res = new_ucmd!()
            .args(&["-f", "-w", "/bin/sh", "-c", "kill -TERM $$"])
            .fails();
        res.code_is(128 + libc::SIGTERM);
        let stderr = res.stderr_str();

        assert!(
            stderr.starts_with("setsid: child ") && stderr.ends_with(" did not exit normally\n"),
            "unexpected stderr: {stderr:?}"
        );
    }

    #[test]
    fn fork_isolates_not_found_error() {
        new_ucmd!()
            .arg("-f")
            .arg("/usr/bin/this-tool-does-not-exist-hopefully")
            .succeeds()
            .no_stdout()
            .stderr_is("setsid: failed to execute /usr/bin/this-tool-does-not-exist-hopefully: No such file or directory\n");
    }

    #[test]
    fn unprivileged_user_cannot_steal_controlling_tty() {
        let shell_cmd = format!(
            "{} setsid -w -c {} setsid -w -c /b/usrin/true",
            get_tests_binary(),
            get_tests_binary()
        );
        UCommand::new()
            .terminal_simulation(true)
            .arg(&shell_cmd)
            .fails()
            .code_is(1)
            .no_stdout()
            .stderr_is(
                "setsid: failed to set the controlling terminal: Operation not permitted\r\n",
            );
    }

    // Runs setsid with `args` under a simulated terminal and checks the
    // controlling terminal in /proc/self/stat, the 7th space-separated item,
    // changes.
    #[cfg(target_os = "linux")]
    fn assert_takes_new_controlling_tty(args: &str) {
        let shell_cmd = format!(
            "/usr/bin/cat /proc/self/stat; {} setsid {args} /usr/bin/cat /proc/self/stat",
            get_tests_binary()
        );

        let cmd_result = UCommand::new()
            .terminal_simulation(true)
            .arg(&shell_cmd)
            .succeeds();

        let output = cmd_result.code_is(0).no_stderr().stdout_str();

        let (before, after) = output
            .split_once('\n')
            .expect("expected 2 lines of output at least");
        let before = before
            .split_whitespace()
            .nth(6)
            .expect("unexpected stat format");
        let after = after
            .split_whitespace()
            .nth(6)
            .expect("unexpected stat format");

        assert_ne!(before, after);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn long_options_take_new_controlling_tty() {
        assert_takes_new_controlling_tty("--wait --ctty");
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn unprivileged_user_can_take_new_controlling_tty() {
        assert_takes_new_controlling_tty("-w -c");
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn setsid_takes_session_leadership() {
        let shell_cmd = format!(
            "/usr/bin/cat /proc/self/stat; {} setsid /usr/bin/cat /proc/self/stat",
            get_tests_binary()
        );

        let cmd_result = UCommand::new()
            .terminal_simulation(true)
            .arg(&shell_cmd)
            .succeeds();

        let output = cmd_result.no_stderr().stdout_str();

        // /proc/self/stat format has session ID as the 6th space-separated
        // item; if we managed to get session leadership, we should see a
        // difference there...
        let (before, after) = output
            .split_once('\n')
            .expect("expected 2 lines of output at least");
        let before = before
            .split_whitespace()
            .nth(5)
            .expect("unexpected stat format");
        let after = after
            .split_whitespace()
            .nth(5)
            .expect("unexpected stat format");

        assert_ne!(before, after);

        // ...and it should actually be the PID of our child! We take the child
        // PID here to avoid differences in handling by different shells or
        // distributions.
        let pid = after.split_whitespace().next().unwrap();
        assert_eq!(after, pid);
    }
}

#[cfg(not(target_family = "unix"))]
mod non_unix {
    use uutests::new_ucmd;

    #[test]
    fn unsupported_platforms() {
        new_ucmd!()
            .arg("/usr/bin/true")
            .fails()
            .code_is(1)
            .stderr_is("setsid: `setsid` is unavailable on non-UNIX-like platforms.\n");
    }
}
