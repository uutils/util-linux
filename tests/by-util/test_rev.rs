// This file is part of the uutils util-linux package.
//
// For the full copyright and license information, please view the LICENSE
// file that was distributed with this source code.

use uutests::{at_and_ucmd, new_ucmd, util::TestScenario};

#[test]
fn test_invalid_arg() {
    new_ucmd!().arg("--definitely-invalid").fails().code_is(1);
}

#[test]
fn test_piped_in_data() {
    new_ucmd!().pipe_in("a test").succeeds().stdout_is("tset a");
}

#[test]
fn test_utf8_characters() {
    // Combining marks reverse separately because reversal is by code point.
    new_ucmd!()
        .env("LC_ALL", "C.UTF-8")
        .pipe_in("aé中🙂b\ne\u{301}x")
        .succeeds()
        .stdout_is_bytes("b🙂中éa\nx\u{301}e".as_bytes());
}

#[test]
fn test_utf8_zero_records() {
    new_ucmd!()
        .env("LC_ALL", "C.UTF-8")
        .arg("-0")
        .pipe_in("é中\0a🙂")
        .succeeds()
        .stdout_is_bytes("中é\0🙂a".as_bytes());
}

#[test]
fn test_c_locale_keeps_byte_reversal() {
    new_ucmd!()
        .env("LC_ALL", "C")
        .pipe_in("é\n")
        .succeeds()
        .stdout_is_bytes([0xa9, 0xc3, b'\n']);
}

#[test]
fn test_invalid_utf8_keeps_byte_reversal() {
    new_ucmd!()
        .env("LC_ALL", "C.UTF-8")
        .pipe_in([0xc3, b'A', b'\n'])
        .succeeds()
        .stdout_is_bytes([b'A', 0xc3, b'\n']);
}

#[test]
fn test_lc_ctype_selects_mode() {
    new_ucmd!()
        .env("LC_ALL", "")
        .env("LANG", "")
        .env("LC_COLLATE", "C.UTF-8")
        .env("LC_CTYPE", "C")
        .pipe_in("é\n")
        .succeeds()
        .stdout_is_bytes([0xa9, 0xc3, b'\n']);

    new_ucmd!()
        .env("LC_ALL", "")
        .env("LANG", "")
        .env("LC_COLLATE", "C")
        .env("LC_CTYPE", "C.UTF-8")
        .pipe_in("é中\n")
        .succeeds()
        .stdout_is_bytes("中é\n".as_bytes());
}

#[test]
fn test_existing_file() {
    let (at, mut ucmd) = at_and_ucmd!();

    at.write("a.txt", "line A\nline B");

    ucmd.arg("a.txt").succeeds().stdout_is("A enil\nB enil");
}

#[test]
fn test_zero() {
    let (at, mut ucmd) = at_and_ucmd!();

    at.write("a.txt", "line A\0line B");

    ucmd.arg("a.txt")
        .arg("--zero")
        .succeeds()
        .stdout_is("A enil\0B enil");
}

#[test]
fn test_multiple_files() {
    let (at, mut ucmd) = at_and_ucmd!();

    at.write("a.txt", "file A\n");
    at.write("b.txt", "file B\n");

    ucmd.args(&["a.txt", "b.txt"])
        .succeeds()
        .stdout_is("A elif\nB elif\n");
}

#[test]
fn test_empty_file() {
    let (at, mut ucmd) = at_and_ucmd!();

    at.touch("empty.txt");

    ucmd.arg("empty.txt").succeeds().no_output();
}

#[test]
fn test_non_existing_file() {
    new_ucmd!()
        .arg("non_existing_file")
        .fails()
        .code_is(1)
        .no_stdout()
        .stderr_contains("cannot open non_existing_file: No such file or directory");
}

#[test]
fn test_non_existing_and_existing_file() {
    let (at, mut ucmd) = at_and_ucmd!();

    at.write("a.txt", "file A");

    ucmd.arg("non_existing_file")
        .arg("a.txt")
        .fails()
        .code_is(1)
        .stderr_contains("cannot open non_existing_file: No such file or directory")
        .stdout_is("A elif");
}

#[test]
#[cfg(unix)]
fn test_stdin_read_error() {
    let (at, mut ucmd) = at_and_ucmd!();

    at.mkdir("dir");

    ucmd.set_stdin(std::fs::File::open(at.plus("dir")).unwrap())
        .fails()
        .code_is(1)
        .no_stdout()
        .stderr_is("rev: cannot read stdin: Is a directory (os error 21)\n");
}

#[test]
#[cfg(unix)]
fn test_directory_and_existing_file() {
    let (at, mut ucmd) = at_and_ucmd!();

    at.mkdir("dir");
    at.write("a.txt", "file A");

    ucmd.arg("dir")
        .arg("a.txt")
        .fails()
        .code_is(1)
        .stderr_is("rev: cannot read dir: Is a directory (os error 21)\n")
        .stdout_is("A elif");
}

#[test]
#[cfg(target_os = "linux")]
fn test_write_error() {
    let dev_full = std::fs::OpenOptions::new()
        .write(true)
        .open("/dev/full")
        .unwrap();

    new_ucmd!()
        .pipe_in("abc\ndef\n")
        .set_stdout(dev_full)
        .fails()
        .code_is(1)
        .stderr_is("rev: write error: No space left on device\n");
}

#[test]
#[cfg(unix)]
fn test_broken_pipe() {
    let ts = TestScenario::new(uutests::util_name!());
    ts.fixtures.write("big.txt", &"abc\n".repeat(100_000));
    let mut child = ts
        .cmd_shell(format!(
            "trap '' PIPE; exec '{}' {} big.txt",
            ts.bin_path.display(),
            ts.util_name
        ))
        .set_stdout(std::process::Stdio::piped())
        .run_no_wait();
    child.close_stdout();
    child.wait().unwrap().success().no_stderr();
}
