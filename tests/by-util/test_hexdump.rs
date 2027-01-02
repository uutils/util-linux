// This file is part of the uutils util-linux package.
//
// For the full copyright and license information, please view the LICENSE
// file that was distributed with this source code.

use uutests::{new_ucmd, util::TestScenario};

#[test]
fn test_invalid_arg() {
    new_ucmd!().arg("--definitely-invalid").fails().code_is(1);
}

#[test]
#[cfg(unix)]
fn test_hexdump_empty_input() {
    new_ucmd!().pipe_in("").succeeds().stdout_is("");
}

#[test]
#[cfg(unix)]
fn test_hexdump_default_format() {
    new_ucmd!()
        .pipe_in("ABCD")
        .succeeds()
        .stdout_is("0000000 4241 4443                              \n0000004\n");

    new_ucmd!()
        .pipe_in("ABC")
        .succeeds()
        .stdout_is("0000000 4241 0043                              \n0000003\n");
}

#[test]
#[cfg(unix)]
fn test_hexdump_canonical_format() {
    new_ucmd!()
        .arg("-C")
        .pipe_in("Hello World!")
        .succeeds()
        .stdout_is(
        "00000000  48 65 6c 6c 6f 20 57 6f  72 6c 64 21              |Hello World!|\n0000000c\n",
    );
}

#[test]
#[cfg(unix)]
fn test_hexdump_one_byte_char() {
    let input = b"Hello \t\n\0\x07\x08\x0B\x0C\r\x80\xFF";
    let expected = [
        "0000000   H   e   l   l   o      \\t  \\n  \\0  \\a  \\b  \\v  \\f  \\r 200 377\n",
        "0000010\n",
    ];

    new_ucmd!()
        .arg("-c")
        .pipe_in(input)
        .succeeds()
        .stdout_is(expected.join(""));
}

#[test]
#[cfg(unix)]
fn test_hexdump_one_byte_octal() {
    new_ucmd!().arg("-b").pipe_in("ABC").succeeds().stdout_is(
        "0000000 101 102 103                                                    \n0000003\n",
    );
}

#[test]
#[cfg(unix)]
fn test_hexdump_one_byte_hex() {
    new_ucmd!().arg("-X").pipe_in("ABC").succeeds().stdout_is(
        "0000000  41  42  43                                                    \n0000003\n",
    );
}

#[test]
#[cfg(unix)]
fn test_hexdump_two_bytes_hex() {
    new_ucmd!().arg("-x").pipe_in("ABCD").succeeds().stdout_is(
        "0000000    4241    4443                                                \n0000004\n",
    );

    new_ucmd!().arg("-x").pipe_in("ABC").succeeds().stdout_is(
        "0000000    4241    0043                                                \n0000003\n",
    );
}

#[test]
#[cfg(unix)]
fn test_hexdump_two_bytes_decimal() {
    new_ucmd!().arg("-d").pipe_in("ABCD").succeeds().stdout_is(
        "0000000   16961   17475                                                \n0000004\n",
    );

    new_ucmd!().arg("-d").pipe_in("ABC").succeeds().stdout_is(
        "0000000   16961   00067                                                \n0000003\n",
    );
}

#[test]
#[cfg(unix)]
fn test_hexdump_two_bytes_octal() {
    new_ucmd!().arg("-o").pipe_in("ABCD").succeeds().stdout_is(
        "0000000  041101  042103                                                \n0000004\n",
    );

    new_ucmd!().arg("-o").pipe_in("ABC").succeeds().stdout_is(
        "0000000  041101  000103                                                \n0000003\n",
    );
}

#[test]
#[cfg(unix)]
fn test_hexdump_multiple_formats() {
    let expected = [
        "00000000  41 42                                             |AB|\n",
        "0000000    4241                                                        \n",
        "00000000  41 42                                             |AB|\n",
        "00000002\n",
    ];

    new_ucmd!()
        .args(&["-C", "-x", "-C"])
        .pipe_in("AB")
        .succeeds()
        .stdout_is(expected.join(""));
}

#[test]
#[cfg(unix)]
fn test_hexdump_squeezing() {
    let input = [
        "AAAAAAAAAAAAAAAA",
        "AAAAAAAAAAAAAAAA",
        "AAAAAAAAAAAAAAAA",
        "AAAAAAAA",
    ];

    let expected_no_squeezing = [
        "00000000  41 41 41 41 41 41 41 41  41 41 41 41 41 41 41 41  |AAAAAAAAAAAAAAAA|\n",
        "00000010  41 41 41 41 41 41 41 41  41 41 41 41 41 41 41 41  |AAAAAAAAAAAAAAAA|\n",
        "00000020  41 41 41 41 41 41 41 41  41 41 41 41 41 41 41 41  |AAAAAAAAAAAAAAAA|\n",
        "00000030  41 41 41 41 41 41 41 41                           |AAAAAAAA|\n",
        "00000038\n",
    ];
    let expected_with_squeezing = [
        "00000000  41 41 41 41 41 41 41 41  41 41 41 41 41 41 41 41  |AAAAAAAAAAAAAAAA|\n",
        "*\n",
        "00000030  41 41 41 41 41 41 41 41                           |AAAAAAAA|\n",
        "00000038\n",
    ];

    new_ucmd!()
        .args(&["-C", "-v"])
        .pipe_in(input.join(""))
        .succeeds()
        .stdout_is(expected_no_squeezing.join(""));

    new_ucmd!()
        .arg("-C")
        .pipe_in(input.join(""))
        .succeeds()
        .stdout_is(expected_with_squeezing.join(""));
}

#[test]
fn test_hexdump_multiple_files() {
    let scene = TestScenario::new("hexdump");
    scene.fixtures.write("file1.txt", "hello");
    scene.fixtures.write("file2.txt", "world");

    scene
        .ucmd()
        .args(&["-C", "file1.txt", "file2.txt"])
        .succeeds()
        .stdout_is(
            "00000000  68 65 6c 6c 6f 77 6f 72  6c 64                    |helloworld|\n0000000a\n",
        );
}

#[test]
fn test_hexdump_multiple_files_with_skip() {
    let scene = TestScenario::new("hexdump");
    scene.fixtures.write("file1.txt", "abc");
    scene.fixtures.write("file2.txt", "def");

    scene
        .ucmd()
        .args(&["-C", "-s", "2", "file1.txt", "file2.txt"])
        .succeeds()
        .stdout_is(
            "00000002  63 64 65 66                                       |cdef|\n00000006\n",
        );
}

#[test]
fn test_hexdump_multiple_files_with_length() {
    let scene = TestScenario::new("hexdump");
    scene.fixtures.write("file1.txt", "abcdefgh");
    scene.fixtures.write("file2.txt", "ijklmnop");

    scene
        .ucmd()
        .args(&["-C", "-n", "10", "file1.txt", "file2.txt"])
        .succeeds()
        .stdout_is(
            "00000000  61 62 63 64 65 66 67 68  69 6a                    |abcdefghij|\n0000000a\n",
        );
}

#[test]
fn test_hexdump_multiple_files_with_skip_and_length() {
    let scene = TestScenario::new("hexdump");
    scene.fixtures.write("file1.txt", "abcdefgh");
    scene.fixtures.write("file2.txt", "ijklmnop");

    scene
        .ucmd()
        .args(&["-C", "-s", "3", "-n", "6", "file1.txt", "file2.txt"])
        .succeeds()
        .stdout_is(
            "00000003  64 65 66 67 68 69                                 |defghi|\n00000009\n",
        );
}

#[test]
fn test_hexdump_open_error() {
    let scene = TestScenario::new("hexdump");
    scene.fixtures.write("valid1.txt", "ABC");
    scene.fixtures.write("valid2.txt", "DEF");

    scene
        .ucmd()
        .args(&["-C", "valid1.txt", "nonexistent.txt", "valid2.txt"])
        .fails()
        .code_is(1)
        .stderr_contains("cannot open 'nonexistent.txt'")
        .stdout_is(
            "00000000  41 42 43 44 45 46                                 |ABCDEF|\n00000006\n",
        );
}

#[test]
#[cfg(target_os = "linux")]
fn test_hexdump_read_error() {
    let scene = TestScenario::new("hexdump");
    scene.fixtures.write("file1.txt", "hello");
    scene.fixtures.write("file2.txt", "world");

    scene
        .ucmd()
        .args(&["-C", "file1.txt", "/proc/self/mem", "file2.txt"])
        .fails()
        .code_is(1)
        .stderr_contains("cannot read '/proc/self/mem'")
        .stdout_is(
            "00000000  68 65 6c 6c 6f 77 6f 72  6c 64                    |helloworld|\n0000000a\n",
        );
}

#[test]
fn test_hexdump_all_files_nonexistent() {
    new_ucmd!()
        .args(&["missing1.txt", "missing2.txt"])
        .fails()
        .code_is(1)
        .stderr_contains("cannot open 'missing1.txt'")
        .stderr_contains("cannot open 'missing2.txt'")
        .stderr_contains("all input file arguments failed");
}

#[test]
#[cfg(unix)]
fn test_hexdump_size_and_length_suffixes() {
    new_ucmd!()
        .args(&["-n", "1K"])
        .pipe_in("A".repeat(2048))
        .succeeds()
        .stdout_is("0000000 4141 4141 4141 4141 4141 4141 4141 4141\n*\n0000400\n");

    new_ucmd!()
        .args(&["-s", "1K"])
        .pipe_in("A".repeat(2048))
        .succeeds()
        .stdout_is("0000400 4141 4141 4141 4141 4141 4141 4141 4141\n*\n0000800\n");
}

#[test]
fn test_hexdump_invalid_skip_and_length() {
    new_ucmd!()
        .args(&["-C", "-s", "invalid"])
        .fails()
        .code_is(1)
        .stderr_contains("invalid skip");

    new_ucmd!()
        .args(&["-C", "-n", "invalid"])
        .fails()
        .code_is(1)
        .stderr_contains("invalid length");
}

#[test]
fn test_hexdump_skip_beyond_named_files() {
    let scene = TestScenario::new("hexdump");
    scene.fixtures.write("file1.txt", "abc");
    scene.fixtures.write("file2.txt", "def");
    scene.fixtures.write("empty.txt", "");

    scene
        .ucmd()
        .args(&["-C", "-s", "100", "file1.txt", "file2.txt"])
        .succeeds()
        .stdout_is("00000006\n");

    scene
        .ucmd()
        .args(&["-s", "5", "file1.txt"])
        .succeeds()
        .stdout_is("0000003\n");

    scene
        .ucmd()
        .args(&["-s", "5", "empty.txt"])
        .succeeds()
        .stdout_is("");
}

#[test]
#[cfg(unix)]
fn test_hexdump_skip_beyond_named_stdin() {
    let scene = TestScenario::new("hexdump");
    scene.fixtures.write("file1.txt", "abc");

    // Named, /dev/stdin is a regular file here, so the offset is its size
    scene
        .ucmd()
        .args(&["-s", "100", "/dev/stdin"])
        .set_stdin(std::fs::File::open(scene.fixtures.plus("file1.txt")).unwrap())
        .succeeds()
        .stdout_is("0000003\n");
}

#[test]
#[cfg(unix)]
fn test_hexdump_skip_device() {
    new_ucmd!()
        .args(&["-s", "5", "/dev/null"])
        .succeeds()
        .stdout_is("0000005\n");

    new_ucmd!()
        .args(&["-C", "-s", "5", "-n", "3", "/dev/zero"])
        .succeeds()
        .stdout_is("00000005  00 00 00                                          |...|\n00000008\n");
}

#[test]
#[cfg(unix)]
fn test_hexdump_skip_beyond_file() {
    new_ucmd!()
        .args(&["-C", "-s", "100"])
        .pipe_in("ABC")
        .succeeds()
        .stdout_is("00000064\n");
}

#[test]
#[cfg(target_os = "linux")]
fn test_hexdump_write_error() {
    let dev_full = std::fs::OpenOptions::new()
        .write(true)
        .open("/dev/full")
        .unwrap();

    new_ucmd!()
        .arg("-C")
        .pipe_in("abc")
        .set_stdout(dev_full)
        .fails()
        .code_is(1)
        .no_stdout()
        .stderr_is("hexdump: write error: No space left on device\n");
}

#[test]
#[cfg(unix)]
fn test_hexdump_broken_pipe() {
    let ts = TestScenario::new(uutests::util_name!());
    let mut child = ts
        .cmd_shell(format!(
            "trap '' PIPE; exec '{}' {} -C -v",
            ts.bin_path.display(),
            ts.util_name
        ))
        .set_stdin(std::fs::File::open("/dev/zero").unwrap())
        .set_stdout(std::process::Stdio::piped())
        .run_no_wait();
    child.close_stdout();
    child.wait().unwrap().success().no_stderr();
}

#[test]
#[cfg(target_os = "linux")]
fn test_hexdump_terminal_output_is_line_buffered() {
    use std::io::{BufRead, BufReader};
    use std::sync::mpsc;
    use std::time::Duration;

    let pty = nix::pty::openpty(None, None).unwrap();
    let mut child = new_ucmd!()
        .arg("-C")
        .set_stdin(std::process::Stdio::piped())
        .set_stdout(pty.slave)
        .run_no_wait();
    child.write_in("0123456789abcdef");

    let (sender, receiver) = mpsc::channel();
    std::thread::spawn(move || {
        let mut line = String::new();
        BufReader::new(std::fs::File::from(pty.master))
            .read_line(&mut line)
            .unwrap();
        sender.send(line).unwrap();
    });
    let line = receiver
        .recv_timeout(Duration::from_secs(10))
        .expect("the first line should reach the terminal before stdin ends");
    assert_eq!(
        line,
        "00000000  30 31 32 33 34 35 36 37  38 39 61 62 63 64 65 66  |0123456789abcdef|\r\n"
    );

    child.close_stdin();
    child.wait().unwrap().success();
}
