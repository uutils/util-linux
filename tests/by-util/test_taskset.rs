// This file is part of the uutils util-linux package.
//
// For the full copyright and license information, please view the LICENSE
// file that was distributed with this source code.

#[cfg(target_os = "linux")]
mod linux {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;
    use uutests::new_ucmd;

    fn cpus_allowed_list(stdout: &str) -> &str {
        stdout
            .lines()
            .find_map(|line| line.strip_prefix("Cpus_allowed_list:"))
            .map(str::trim)
            .expect("Cpus_allowed_list not found in /proc/self/status")
    }

    #[test]
    fn test_get_affinity_of_self() {
        let pid = std::process::id().to_string();
        new_ucmd!()
            .args(&["-p", &pid])
            .succeeds()
            .stdout_contains("current affinity mask");
    }

    #[test]
    fn test_get_affinity_list_format() {
        let pid = std::process::id().to_string();
        new_ucmd!()
            .args(&["-c", "-p", &pid])
            .succeeds()
            .stdout_contains("current affinity list");
    }

    #[test]
    fn test_get_affinity_all_tasks() {
        let pid = std::process::id().to_string();
        new_ucmd!()
            .args(&["-a", "-p", &pid])
            .succeeds()
            .stdout_contains("current affinity mask");
    }

    #[test]
    fn test_set_affinity_of_self() {
        let pid = std::process::id().to_string();
        // Read current mask and set it back to itself — always safe
        let output = new_ucmd!().args(&["-p", &pid]).succeeds();
        let stdout = output.stdout_str();
        let mask = stdout.split_whitespace().last().unwrap().to_string();
        new_ucmd!()
            .args(&["-p", &mask, &pid])
            .succeeds()
            .stdout_contains("current affinity mask")
            .stdout_contains("new affinity mask");
    }

    #[test]
    fn test_set_affinity_all_tasks() {
        let pid = std::process::id().to_string();
        let output = new_ucmd!().args(&["-p", &pid]).succeeds();
        let stdout = output.stdout_str();
        let mask = stdout.split_whitespace().last().unwrap().to_string();
        new_ucmd!()
            .args(&["-a", "-p", &mask, &pid])
            .succeeds()
            .stdout_contains("current affinity mask")
            .stdout_contains("new affinity mask");
    }

    #[test]
    fn test_get_affinity_pid_zero() {
        let res = new_ucmd!().args(&["-p", "0"]).succeeds();
        res.no_stderr().stdout_contains("current affinity mask");
        assert!(!res.stdout_str().starts_with("pid 0's "));
    }

    #[test]
    fn test_get_affinity_all_tasks_pid_zero() {
        let res = new_ucmd!().args(&["-a", "-p", "0"]).succeeds();
        res.no_stderr().stdout_contains("current affinity mask");
        assert!(!res.stdout_str().starts_with("pid 0's "));
    }

    #[test]
    fn test_set_affinity_rereads_clamped_mask() {
        // Operates on pid 0 (the taskset child itself), so the test runner's
        // own affinity is never modified.
        let res = new_ucmd!().args(&["-c", "-p", "0,1023", "0"]).succeeds();
        res.no_stderr();
        let stdout = res.stdout_str();
        let current = stdout
            .lines()
            .find(|l| l.contains("current affinity list:"))
            .and_then(|l| l.rsplit(": ").next())
            .expect("missing current affinity list line");
        let updated = stdout
            .lines()
            .find(|l| l.contains("new affinity list:"))
            .and_then(|l| l.rsplit(": ").next())
            .expect("missing new affinity list line");
        // On any host with fewer than 1024 CPUs, the kernel clamps CPU 1023 away.
        if !current.contains("1023") {
            assert_eq!(updated, "0");
        }
    }

    #[test]
    fn test_exec_with_comma_hex_mask() {
        // Comma-separated hex mask format as produced by /proc/<pid>/status
        let res = new_ucmd!()
            .args(&["0,1", "cat", "/proc/self/status"])
            .succeeds();
        res.no_stderr();
        assert_eq!(cpus_allowed_list(res.stdout_str()), "0");
    }

    #[test]
    fn test_exec_with_hex_mask() {
        let res = new_ucmd!()
            .args(&["0x1", "cat", "/proc/self/status"])
            .succeeds();
        res.no_stderr();
        assert_eq!(cpus_allowed_list(res.stdout_str()), "0");
    }

    #[test]
    fn test_exec_with_cpu_list() {
        let res = new_ucmd!()
            .args(&["-c", "0", "cat", "/proc/self/status"])
            .succeeds();
        res.no_stderr();
        assert_eq!(cpus_allowed_list(res.stdout_str()), "0");
    }

    #[test]
    fn test_exec_command_with_flags() {
        new_ucmd!()
            .args(&["0x1", "echo", "-p", "--help"])
            .succeeds()
            .no_stderr()
            .stdout_is("-p --help\n");
    }

    #[test]
    fn test_exec_non_utf8_arg() {
        let raw = b"arg-\xff-end";
        let res = new_ucmd!()
            .arg("0x1")
            .arg("printf")
            .arg("%s")
            .arg(OsStr::from_bytes(raw))
            .succeeds();
        res.no_stderr();
        assert_eq!(res.stdout(), raw);
    }

    #[test]
    fn test_exec_zero_mask_reports_real_pid() {
        let res = new_ucmd!().args(&["0x0", "true"]).fails();
        res.code_is(1);
        let stderr = res.stderr_str();
        assert!(stderr.contains("failed to set pid "), "stderr: {stderr}");
        assert!(stderr.contains("Invalid argument"), "stderr: {stderr}");
        assert!(!stderr.contains("pid 0's"), "stderr: {stderr}");
        assert!(!stderr.contains("EINVAL:"), "stderr: {stderr}");
    }

    #[test]
    fn test_missing_pid() {
        new_ucmd!()
            .arg("-p")
            .fails()
            .code_is(1)
            .stderr_contains("missing argument: PID");
    }

    #[test]
    fn test_pid_too_many_args() {
        let pid = std::process::id().to_string();
        new_ucmd!()
            .args(&["-p", "0x1", &pid, "extra"])
            .fails()
            .code_is(1)
            .stderr_contains("too many arguments");
    }

    #[test]
    fn test_missing_command() {
        new_ucmd!()
            .arg("0x1")
            .fails()
            .code_is(1)
            .stderr_contains("mask/list and command required");
    }

    #[test]
    fn test_invalid_hex_mask() {
        new_ucmd!()
            .args(&["0xgg", "true"])
            .fails()
            .code_is(1)
            .stderr_contains("failed to parse CPU mask: 0xgg");
    }

    #[test]
    fn test_invalid_cpu_list() {
        new_ucmd!()
            .args(&["-c", "abc", "true"])
            .fails()
            .code_is(1)
            .stderr_contains("failed to parse CPU list: abc");
    }

    #[test]
    fn test_invalid_pid() {
        new_ucmd!()
            .args(&["-p", "abc"])
            .fails()
            .code_is(1)
            .stderr_contains("invalid PID argument: 'abc'");
        new_ucmd!()
            .args(&["-p", "0 "])
            .fails()
            .code_is(1)
            .stderr_contains("invalid PID argument: '0 '");
    }

    #[test]
    fn test_pid_leading_whitespace() {
        new_ucmd!()
            .args(&["-p", " 0"])
            .succeeds()
            .no_stderr()
            .stdout_contains("current affinity mask");
    }

    #[test]
    fn test_command_not_found() {
        new_ucmd!()
            .args(&["0x1", "this-command-does-not-exist-for-taskset-test"])
            .fails()
            .code_is(127)
            .stderr_contains("failed to execute");
    }

    #[test]
    fn test_command_not_executable() {
        let dir = tempfile::tempdir().unwrap();
        new_ucmd!()
            .args(&["0x1", dir.path().to_str().unwrap()])
            .fails()
            .code_is(126)
            .stderr_contains("failed to execute");
    }
}

#[cfg(not(target_os = "linux"))]
mod non_linux {
    use uutests::new_ucmd;

    #[test]
    fn test_unsupported_platform() {
        new_ucmd!()
            .args(&["0x1", "true"])
            .fails()
            .code_is(1)
            .stderr_contains("available only on Linux");
    }
}
