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
fn test_missing_args() {
    new_ucmd!()
        .fails()
        .code_is(1)
        .stderr_contains("required arguments were not provided");
}

#[cfg(target_os = "linux")]
mod linux {
    use uutests::{at_and_ucmd, new_ucmd};

    #[test]
    fn test_generate_destination() {
        let (at, mut ucmd) = at_and_ucmd!();
        at.write("q", "0123456789");
        ucmd.args(&["q", "z", "2:0:3"]).succeeds().no_output();
        assert_eq!(at.read("z"), "234");
    }

    #[test]
    fn test_multiple_ranges() {
        let (at, mut ucmd) = at_and_ucmd!();
        at.write("q", "0123456789");
        ucmd.args(&["q", "z", "0::5", "1::"]).succeeds();
        assert_eq!(at.read("z"), "01234123456789");
    }

    #[test]
    fn test_continue_after_short_copy() {
        let (at, mut ucmd) = at_and_ucmd!();
        at.write("q", "0123456789");
        ucmd.args(&["q", "z", "8:0:5", "0::2"]).succeeds();
        assert_eq!(at.read("z"), "8901");
    }

    #[test]
    fn test_overlapping_destination() {
        let (at, mut ucmd) = at_and_ucmd!();
        at.write("q", "0123456789");
        ucmd.args(&["q", "z", "0:0:5", "5:2:5"]).succeeds();
        assert_eq!(at.read("z"), "0156789");
    }

    #[test]
    fn test_destination_is_not_truncated() {
        let (at, mut ucmd) = at_and_ucmd!();
        at.write("q", "0123456789");
        at.write("z", "abcdefghijkl");
        ucmd.args(&["q", "z", "0:2:3"]).succeeds();
        assert_eq!(at.read("z"), "ab012fghijkl");
    }

    #[test]
    fn test_offset_above_4_gib() {
        let (at, mut ucmd) = at_and_ucmd!();
        at.write("q", "0123456789");
        ucmd.args(&["q", "z", "0:5000000000:1"]).succeeds();
        assert_eq!(at.metadata("z").len(), 5_000_000_001);
    }

    #[test]
    fn test_source_offset_at_and_beyond_end() {
        let (at, mut ucmd) = at_and_ucmd!();
        at.write("q", "0123456789");
        ucmd.args(&["q", "z", "10:0:5", "11:0:5"])
            .fails_with_code(1)
            .stderr_only("copyfilerange: q offset 11 is beyond file size of 10\n");
    }

    #[test]
    fn test_overlap_in_same_file() {
        let (at, mut ucmd) = at_and_ucmd!();
        at.write("q", "0123456789");
        ucmd.args(&["q", "q", "0:2:5"])
            .fails_with_code(1)
            .stderr_contains(
                "failed to copy range 0:2:5 from q to q with 5 remaining: Invalid argument",
            );
        assert_eq!(at.read("q"), "0123456789");
    }

    #[test]
    fn test_append_to_source_keeps_original_size() {
        let (at, mut ucmd) = at_and_ucmd!();
        at.write("q", "0123456789");
        // The second range starts at the original end, so it copies nothing.
        ucmd.args(&["q", "q", "0:10:5", "10:2:0"]).succeeds();
        assert_eq!(at.read("q"), "012345678901234");
    }

    #[test]
    fn test_verbose() {
        let (at, mut ucmd) = at_and_ucmd!();
        at.write("q", "0123456789");
        ucmd.args(&["-v", "q", "z", "0:0:100"])
            .succeeds()
            .stdout_only("copy_file_range q to z 0:0:100\ncopy_file_range q to z 10:10:90\n");
    }

    #[test]
    fn test_ranges_before_invalid_range_are_copied() {
        let (at, mut ucmd) = at_and_ucmd!();
        at.write("q", "0123456789");
        ucmd.args(&["q", "z", "0:0:2", "bad", "3::2"])
            .fails_with_code(1)
            .stderr_contains("invalid range format: bad");
        assert_eq!(at.read("z"), "01");
    }

    #[test]
    fn test_range_files_come_before_arguments() {
        let (at, mut ucmd) = at_and_ucmd!();
        at.write("q", "0123456789");
        at.write("r1", "0:0:2\n4::2\n");
        at.write("r2", "6::1");
        ucmd.args(&["q", "z", "8::1", "-r", "r1", "--ranges", "r2"])
            .succeeds();
        assert_eq!(at.read("z"), "014568");
    }

    #[test]
    fn test_empty_line_in_range_file() {
        let (at, mut ucmd) = at_and_ucmd!();
        at.write("q", "0123456789");
        at.write("r", "0:0:2\n\n4::2\n");
        ucmd.args(&["-r", "r", "q", "z"])
            .fails_with_code(1)
            .stderr_contains("Empty line in range file r is not allowed");
        assert_eq!(at.read("z"), "01");
    }

    #[test]
    fn test_missing_files() {
        new_ucmd!()
            .args(&["q", "z", "::"])
            .fails_with_code(1)
            .stderr_contains("cannot open source q: No such file or directory");

        let (at, mut ucmd) = at_and_ucmd!();
        at.write("q", "0123456789");
        ucmd.args(&["-r", "r", "q", "z"])
            .fails_with_code(1)
            .stderr_contains("cannot open range file r: No such file or directory");
    }
}
