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
fn test_nologin_args() {
    let args_to_try: &[&[&str]] = &[
        &[],
        &["-c", "command"],
        &["--init-file", "file"],
        &["-i"],
        &["--interactive"],
        &["-l"],
        &["--login"],
        &["--noprofile"],
        &["--norc"],
        &["--posix"],
        &["--rcfile", "file"],
        &["--restricted"],
        &["-r"],
    ];
    for args in args_to_try {
        new_ucmd!()
            .args(args)
            .fails()
            .code_is(1)
            .stdout_contains("This account is currently not available.");
    }
}

#[test]
fn test_nologin_ignores_operands() {
    let args_to_try: &[&[&str]] = &[&["operand"], &["a", "b"], &["--", "-V"]];
    for args in args_to_try {
        new_ucmd!()
            .args(args)
            .fails()
            .code_is(1)
            .stdout_is("This account is currently not available.\n")
            .no_stderr();
    }
}

#[test]
fn test_nologin_help_and_version_exit_1() {
    // util-linux nologin exits with EXIT_FAILURE for --help and --version too.
    for arg in ["--help", "-h"] {
        new_ucmd!()
            .arg(arg)
            .fails()
            .code_is(1)
            .stdout_contains("Politely refuse a login.")
            .stdout_does_not_contain("This account is currently not available.");
    }
    for arg in ["--version", "-V"] {
        new_ucmd!()
            .arg(arg)
            .fails()
            .code_is(1)
            .stdout_contains("nologin")
            .stdout_does_not_contain("This account is currently not available.");
    }
}

#[test]
fn test_nologin_unknown_option_is_usage_error() {
    new_ucmd!()
        .args(&["-z", "x"])
        .fails()
        .code_is(1)
        .stdout_is("")
        .stderr_contains("-z");
}
