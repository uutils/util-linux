// This file is part of the uutils util-linux package.
//
// For the full copyright and license information, please view the LICENSE
// file that was distributed with this source code.

use uutests::{new_ucmd, util::TestScenario};

// The reason an open fails is worded by the operating system.
#[cfg(not(windows))]
const NOT_FOUND: &str = "No such file or directory";
#[cfg(windows)]
const NOT_FOUND: &str = "The system cannot find the file specified.";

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
        .stderr_contains(format!("nonexistent.txt: {NOT_FOUND}\n"))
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
        .stderr_contains(format!("missing1.txt: {NOT_FOUND}\n"))
        .stderr_contains(format!("missing2.txt: {NOT_FOUND}\n"))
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
        .stderr_only("hexdump: failed to parse offset: 'invalid': Invalid argument\n");

    new_ucmd!()
        .args(&["-C", "-n", "invalid"])
        .fails()
        .code_is(1)
        .stderr_only("hexdump: failed to parse length: 'invalid': Invalid argument\n");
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
fn test_hexdump_number_syntax() {
    for (arg, expected) in [
        ("0x10", "0000010\n"),
        ("0X10", "0000010\n"),
        ("+16", "0000010\n"),
        (" 16", "0000010\n"),
        ("020", "0000010\n"),
    ] {
        let scene = TestScenario::new("hexdump");
        scene.fixtures.write("input", &"A".repeat(16));
        let result = scene.ucmd().args(&["-s", arg, "input"]).succeeds();
        assert!(result.stdout_str().ends_with(expected), "{arg}");
    }
}

#[test]
fn test_hexdump_rejects_bad_numbers() {
    for (option, what) in [("-s", "offset"), ("-n", "length")] {
        for arg in ["1b", "-1", "1.5", "0x", "1+"] {
            new_ucmd!()
                .args(&[option, arg])
                .fails()
                .code_is(1)
                .stderr_only(format!(
                    "hexdump: failed to parse {what}: '{arg}': Invalid argument\n"
                ));
        }
        new_ucmd!()
            .args(&[option, "99999999999999999999"])
            .fails()
            .code_is(1)
            .stderr_only(format!(
                "hexdump: failed to parse {what}: '99999999999999999999': Numerical result out of range\n"
            ));
    }
}

#[test]
fn test_hexdump_last_skip_and_length_win() {
    let scene = TestScenario::new("hexdump");
    scene.fixtures.write("input", "abcdefgh");
    scene
        .ucmd()
        .args(&["-n", "3", "-n", "4", "-s", "1", "-s", "2", "input"])
        .succeeds()
        .stdout_is("0000002 6463 6665                              \n0000006\n");
}

#[test]
fn test_hexdump_skip_with_missing_file_prints_no_offset() {
    new_ucmd!()
        .args(&["-C", "-s", "16", "missing.txt"])
        .fails()
        .code_is(1)
        .stdout_is("")
        .stderr_contains(format!("missing.txt: {NOT_FOUND}"));
}

#[test]
fn test_hexdump_hex_digit_b_is_not_a_suffix() {
    let scene = TestScenario::new("hexdump");
    scene.fixtures.write("input", &"A".repeat(27));
    scene
        .ucmd()
        .args(&["-s", "0x1b", "input"])
        .succeeds()
        .stdout_is("000001b\n");
}

#[test]
fn test_hexdump_unit_spellings() {
    let scene = TestScenario::new("hexdump");
    scene.fixtures.write("input", &"A".repeat(2048));
    for (arg, end) in [
        ("1kb", "00003e8"),
        ("1Kib", "0000400"),
        ("0x1kb", "00003e8"),
    ] {
        let output = scene
            .ucmd()
            .args(&["-s", arg, "input"])
            .succeeds()
            .stdout_move_str();
        assert!(output.starts_with(end), "{arg}");
    }
    for arg in [
        "kb", "1R", "1Q", "1RB", "1QB", "1Rb", "1Qb", "1RiB", "1QiB", "1rib", "1qib",
    ] {
        new_ucmd!()
            .args(&["-n", arg])
            .fails()
            .code_is(1)
            .stderr_only(format!(
                "hexdump: failed to parse length: '{arg}': Invalid argument\n"
            ));
    }
}

#[test]
fn test_hexdump_every_repeated_value_is_validated() {
    new_ucmd!()
        .args(&["-s", "abc", "-s", "3"])
        .fails()
        .code_is(1)
        .stderr_only("hexdump: failed to parse offset: 'abc': Invalid argument\n");
}

#[test]
fn test_hexdump_zero_length_prints_nothing() {
    new_ucmd!()
        .args(&["-n", "0", "-s", "5", "missing.txt"])
        .succeeds()
        .no_output();
}
