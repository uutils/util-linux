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
    use std::process::{Child, Command, Stdio};
    use uutests::new_ucmd;

    struct Sleeper(Child);

    impl Sleeper {
        fn new() -> Self {
            Self(
                Command::new("sleep")
                    .arg("30")
                    .stdout(Stdio::null())
                    .spawn()
                    .unwrap(),
            )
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
