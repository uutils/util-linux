// This file is part of the uutils util-linux package.
//
// For the full copyright and license information, please view the LICENSE
// file that was distributed with this source code.
// spell-checker:ignore (words) symdir somefakedir

use uutests::new_ucmd;

#[test]
fn test_invalid_arg() {
    new_ucmd!().arg("--definitely-invalid").fails().code_is(1);
}

#[cfg(target_os = "linux")]
mod linux {
    use std::os::unix::process::CommandExt;
    use std::process::{Child, Command, Stdio};
    use uutests::util::TestScenario;
    use uutests::{new_ucmd, util_name};

    struct Sleeper(Child);

    impl Sleeper {
        fn command() -> Command {
            let mut command = Command::new("sleep");
            command.arg("30").stdout(Stdio::null());
            command
        }
        fn new() -> Self {
            Self(Self::command().spawn().unwrap())
        }
        fn in_own_group() -> Self {
            Self(Self::command().process_group(0).spawn().unwrap())
        }
        fn pid(&self) -> u32 {
            self.0.id()
        }
    }

    impl Drop for Sleeper {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }

    #[test]
    fn test_set_priority_with_and_without_option() {
        let child = Sleeper::new();
        let pid = child.pid();
        new_ucmd!()
            .args(&["-n", "5", "-p", &pid.to_string()])
            .succeeds()
            .stdout_contains(format!("{pid} (process ID) old priority "))
            .stdout_contains(", new priority 5\n");
        // the priority is absolute unless --relative is given
        new_ucmd!()
            .args(&["7", &pid.to_string()])
            .succeeds()
            .stdout_contains(format!("{pid} (process ID) old priority "))
            .stdout_contains(", new priority 7\n");
        new_ucmd!()
            .args(&["--relative", "2", &pid.to_string()])
            .succeeds()
            .stdout_contains(format!("{pid} (process ID) old priority "))
            .stdout_contains(", new priority 9\n");
        // out of range values are clamped
        new_ucmd!()
            .args(&["--priority", "99", "--pid", &pid.to_string()])
            .succeeds()
            .stdout_contains(format!("{pid} (process ID) old priority "))
            .stdout_contains(", new priority 19\n");
    }

    #[test]
    fn test_posixly_correct_makes_n_relative() {
        let child = Sleeper::new();
        let pid = child.pid().to_string();
        new_ucmd!()
            .args(&["--priority", "10", &pid])
            .succeeds()
            .stdout_contains(", new priority 10\n");
        new_ucmd!()
            .env("POSIXLY_CORRECT", "1")
            .args(&["-n", "2", &pid])
            .succeeds()
            .stdout_contains("old priority 10, new priority 12\n");
        new_ucmd!()
            .args(&["-n", "14", &pid])
            .succeeds()
            .stdout_contains("old priority 12, new priority 14\n");
    }

    #[test]
    fn test_priority_is_truncated_to_int() {
        let child = Sleeper::new();
        new_ucmd!()
            .args(&["4294967301", &child.pid().to_string()])
            .succeeds()
            .stdout_contains(", new priority 5\n");
    }

    #[test]
    fn test_write_error() {
        let child = Sleeper::new();
        let pid = child.pid().to_string();
        let full = std::fs::OpenOptions::new()
            .write(true)
            .open("/dev/full")
            .unwrap();
        new_ucmd!()
            .args(&["-n", "11", &pid, &pid])
            .set_stdout(full)
            .fails()
            .code_is(1)
            .stderr_is("renice: write error: No space left on device\n");
    }

    #[test]
    fn test_process_group() {
        let child = Sleeper::in_own_group();
        let pgrp = child.pid();
        new_ucmd!()
            .args(&["-n", "8", "-g", &pgrp.to_string()])
            .succeeds()
            .stdout_contains(format!("{pgrp} (process group ID) old priority "))
            .stdout_contains(", new priority 8\n");
    }

    #[test]
    fn test_user() {
        // -u changes every process of the user, so run it in a new PID
        // namespace: the kernel only selects the processes visible in it
        let unshare = ["--user", "--map-root-user", "--pid", "--fork"];
        let available = Command::new("unshare")
            .args(unshare)
            .arg("true")
            .output()
            .is_ok_and(|o| o.status.success());
        if !available {
            println!("test skipped: cannot create a user and PID namespace");
            return;
        }
        let scene = TestScenario::new(util_name!());
        let script = r#"sleep 30 & "$0" "$1" -n 19 -u 0 && "$0" "$1" --relative 0 -p $!"#;
        scene
            .cmd("unshare")
            .args(&unshare)
            .args(&["sh", "-c", script])
            .arg(&scene.bin_path)
            .arg(&scene.util_name)
            .succeeds()
            .stdout_contains("0 (user ID) old priority ")
            .stdout_contains(", new priority 19\n")
            .stdout_contains("(process ID) old priority 19, new priority 19\n");
    }

    #[test]
    fn test_several_ids_keep_going_after_an_error() {
        let child = Sleeper::new();
        let pid = child.pid();
        new_ucmd!()
            .args(&["-n", "3", "-p", "abc", &pid.to_string()])
            .fails()
            .code_is(1)
            .stderr_is("renice: bad process ID value: abc\n")
            .stdout_contains(format!("{pid} (process ID) old priority "))
            .stdout_contains(", new priority 3\n");
    }

    #[test]
    fn test_missing_process_and_user() {
        new_ucmd!()
            .args(&["-n", "1", "-p", "2147483647"])
            .fails()
            .code_is(1)
            .stderr_is(
                "renice: failed to get priority for 2147483647 (process ID): No such process\n",
            );
        new_ucmd!()
            .args(&["-n", "1", "-u", "no-such-user-here"])
            .fails()
            .code_is(1)
            .stderr_is("renice: unknown user no-such-user-here\n");
        new_ucmd!()
            .args(&["-n", "1", "-g", "-3"])
            .fails()
            .code_is(1)
            .stderr_is("renice: bad process group ID value: -3\n");
    }
}

#[test]
fn test_invalid_priority() {
    new_ucmd!()
        .args(&["-n", "abc", "1"])
        .fails()
        .code_is(1)
        .stderr_contains("renice: invalid priority 'abc'");
    new_ucmd!()
        .args(&["-n", "1.5", "1"])
        .fails()
        .code_is(1)
        .stderr_contains("invalid priority '1.5'");
}

#[test]
fn test_not_enough_arguments() {
    for args in [&[][..], &["5"], &["-n", "5"], &["-n"]] {
        new_ucmd!()
            .args(args)
            .fails()
            .code_is(1)
            .stderr_contains("renice: not enough arguments");
    }
}
