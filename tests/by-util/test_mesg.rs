// This file is part of the uutils util-linux package.
//
// For the full copyright and license information, please view the LICENSE
// file that was distributed with this source code.

use uutests::new_ucmd;

#[test]
fn test_invalid_verb() {
    new_ucmd!().arg("foo").fails().code_is(1);
}

#[test]
#[cfg(target_family = "unix")]
fn test_no_terminal() {
    for args in &[vec![], vec!["y"], vec!["n"]] {
        new_ucmd!()
            .args(args)
            .fails()
            .code_is(2)
            .stderr_contains("stdin/stdout/stderr is not a terminal");
    }
}

#[cfg(target_family = "unix")]
fn on_pty(mode: u32, args: &[&str]) -> (uutests::util::CmdResult, u32) {
    use std::os::unix::fs::PermissionsExt;
    let pty = nix::pty::openpty(None, None).unwrap();
    let slave = std::fs::File::from(pty.slave.try_clone().unwrap());
    slave
        .set_permissions(PermissionsExt::from_mode(mode))
        .unwrap();
    let result = new_ucmd!()
        .args(args)
        .set_stdin(std::process::Stdio::from(slave))
        .run();
    // Permissions::mode is a u32 everywhere, unlike st_mode.
    let slave = std::fs::File::from(pty.slave);
    let mode = slave.metadata().unwrap().permissions().mode() & 0o777;
    (result, mode)
}

#[test]
#[cfg(target_family = "unix")]
fn test_enable_sets_group_and_other_write() {
    for (before, after) in [(0o620, 0o622), (0o600, 0o622), (0o644, 0o666)] {
        let (result, mode) = on_pty(before, &["y"]);
        result.success().no_output();
        assert_eq!(mode, after);
    }
}

#[test]
#[cfg(target_family = "unix")]
fn test_disable_clears_group_and_other_write() {
    let (result, mode) = on_pty(0o666, &["n"]);
    result.code_is(1).no_output();
    assert_eq!(mode, 0o644);
}

#[test]
#[cfg(target_family = "unix")]
fn test_only_the_first_letter_counts() {
    for (arg, code, after) in [
        ("Y", 0, 0o622),
        ("yes", 0, 0o622),
        ("No", 1, 0o600),
        ("n", 1, 0o600),
    ] {
        let (result, mode) = on_pty(0o620, &[arg]);
        result.code_is(code);
        assert_eq!(mode, after, "{arg}");
    }
    let (result, mode) = on_pty(0o620, &["y", "n", "whatever"]);
    result.success();
    assert_eq!(mode, 0o622);
}

#[test]
#[cfg(target_family = "unix")]
fn test_invalid_argument_message() {
    for arg in ["x", ""] {
        let (result, mode) = on_pty(0o620, &[arg]);
        // The hint names the binary as it was run (`util-linux mesg` here).
        let result = result.code_is(1).no_stdout();
        let stderr = result.stderr_str();
        assert!(
            stderr.starts_with(&format!("mesg: invalid argument: {arg}\nTry '")),
            "{stderr}"
        );
        assert!(
            stderr.ends_with("mesg --help' for more information.\n"),
            "{stderr}"
        );
        assert_eq!(mode, 0o620);
    }
}

#[test]
#[cfg(target_family = "unix")]
fn test_repeated_verbose() {
    let (result, _) = on_pty(0o620, &["-v", "-v", "y"]);
    result
        .success()
        .stdout_is("write access to your terminal is allowed\n");
}

#[test]
#[cfg(target_family = "unix")]
fn test_verbose_and_query() {
    let (result, _) = on_pty(0o620, &["-v", "y"]);
    result
        .success()
        .stdout_is("write access to your terminal is allowed\n");
    let (result, _) = on_pty(0o644, &["-v", "n"]);
    result
        .code_is(1)
        .stdout_is("write access to your terminal is denied\n");
    let (result, _) = on_pty(0o622, &[]);
    result.success().stdout_is("is y\n");
    let (result, _) = on_pty(0o600, &[]);
    result.code_is(1).stdout_is("is n\n");
}

#[cfg(not(target_family = "unix"))]
mod non_unix {
    use uutests::new_ucmd;

    #[test]
    fn test_fails_on_unsupported_platforms() {
        new_ucmd!()
            .fails()
            .code_is(1)
            .stderr_is("mesg: `mesg` is available only on Unix platforms.\n");
    }
}
