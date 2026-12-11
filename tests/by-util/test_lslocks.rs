// This file is part of the uutils util-linux package.
//
// For the full copyright and license information, please view the LICENSE
// file that was distributed with this source code.

#[cfg(target_os = "linux")]
use uutests::new_ucmd;

#[test]
#[cfg(target_os = "linux")]
fn test_column_headers() {
    let res = new_ucmd!().succeeds();
    let stdout = res.no_stderr().stdout_str();

    let header_line = stdout.lines().next().unwrap();
    let cols: Vec<_> = header_line.split_whitespace().collect();

    assert_eq!(
        cols,
        ["COMMAND", "PID", "TYPE", "SIZE", "MODE", "M", "START", "END", "PATH"]
    );
}

#[test]
#[cfg(target_os = "linux")]
fn test_repeated_options_last_wins() {
    new_ucmd!()
        .args(&["-o", "PID", "-o", "TYPE", "-p", "1", "-p", "0"])
        .succeeds()
        .stdout_contains("TYPE")
        .stdout_does_not_contain("PID");
}

#[test]
#[cfg(target_os = "linux")]
fn test_operands_are_ignored() {
    new_ucmd!().args(&["-n", "operand"]).succeeds();
}

#[test]
#[cfg(target_os = "linux")]
fn test_pid_parsing() {
    new_ucmd!().args(&["-p", " 1"]).succeeds();
    new_ucmd!().args(&["-p", "-1"]).succeeds();
    new_ucmd!()
        .args(&["-p", "1x"])
        .fails()
        .code_is(1)
        .stderr_contains("invalid PID argument: '1x'");
    new_ucmd!()
        .args(&["-p", "99999999999"])
        .fails()
        .code_is(1)
        .stderr_contains("Numerical result out of range");
}

#[test]
#[cfg(target_os = "linux")]
fn test_every_pid_is_checked() {
    new_ucmd!()
        .args(&["-p", "abc", "-p", "1"])
        .fails()
        .code_is(1);
    new_ucmd!()
        .args(&["-p", "abc", "--help"])
        .fails()
        .code_is(1);
}

#[test]
#[cfg(target_os = "linux")]
fn test_negative_pid_matches_nothing() {
    new_ucmd!()
        .args(&["-p", "-1", "-o", "PID"])
        .succeeds()
        .no_stdout();
}
