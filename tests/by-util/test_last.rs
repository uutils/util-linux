// This file is part of the uutils util-linux package.
//
// For the full copyright and license information, please view the LICENSE
// file that was distributed with this source code.
// spell-checker:ignore (words) symdir somefakedir

use uutests::at_and_ucmd;
#[cfg(unix)]
use uutests::new_ucmd;
#[cfg(unix)]
use uutests::util::TestScenario;
#[cfg(unix)]
use uutests::util_name;

#[cfg(all(unix, not(target_os = "macos")))]
use regex::Regex;

#[test]
#[cfg(unix)]
fn test_invalid_arg() {
    new_ucmd!().arg("--definitely-invalid").fails().code_is(1);
}

#[test]
#[cfg(unix)]
fn test_help_usage() {
    let stdout = new_ucmd!()
        .arg("--help")
        .succeeds()
        .stdout_str()
        .to_string();
    let usage_lines: Vec<_> = stdout
        .split("\n\n")
        .find(|block| block.starts_with("Usage: "))
        .unwrap()
        .lines()
        .collect();
    assert_eq!(usage_lines.len(), 1, "usage: {usage_lines:?}");
    assert!(
        usage_lines[0].ends_with("last [options] [<username>...] [<tty>...]"),
        "usage: {:?}",
        usage_lines[0]
    );
}

#[test]
#[cfg(all(unix, not(target_os = "macos")))]
fn test_last() {
    let regex = Regex::new("still running|still logged in").unwrap();
    TestScenario::new(util_name!())
        .ucmd()
        .arg("--file")
        .arg("last.input.1")
        .succeeds()
        .stdout_matches(&regex);
}

#[test]
#[cfg(all(unix, not(target_os = "macos")))]
fn test_limit_arg() {
    let line_check = |input: &str| input.lines().count() == 3;
    new_ucmd!()
        .arg("--file")
        .arg("last.input.1")
        .arg("--limit=1")
        .succeeds()
        .stdout_str_check(line_check);
}

#[test]
// The -x flag generally adds two rows "shutdown" and "runlevel"
// "shutdown" cannot be checked for since not every machine will have shutdown
// "runlevel" only makes sense for Linux systems, so only Linux is included for
// this test.
#[cfg(target_os = "linux")]
#[ignore = "fails on Arch Linux"]
fn test_system_arg() {
    new_ucmd!().arg("-x").succeeds().stdout_contains("runlevel");
}

#[test]
#[cfg(all(unix, not(target_os = "macos")))]
fn test_timestamp_format_no_time() {
    let regex = Regex::new(" [0-9][0-9]:[0-9][0-9] ").unwrap();
    new_ucmd!()
        .arg("--file")
        .arg("last.input.1")
        .arg("--time-format=notime")
        .succeeds()
        .stdout_contains("ferris")
        .stdout_does_not_match(&regex);
}

#[test]
#[cfg(all(unix, not(target_os = "macos")))]
fn test_timestamp_format_short() {
    let regex = Regex::new(" [0-9][0-9]:[0-9][0-9] ").unwrap();
    new_ucmd!()
        .arg("--file")
        .arg("last.input.1")
        .arg("--time-format=short")
        .succeeds()
        .stdout_matches(&regex);
}

#[test]
#[cfg(all(unix, not(target_os = "macos")))]
fn test_timestamp_format_full() {
    let regex = Regex::new(" [0-9][0-9]:[0-9][0-9]:[0-9][0-9] ").unwrap();
    new_ucmd!()
        .arg("--file")
        .arg("last.input.1")
        .arg("--time-format=full")
        .succeeds()
        .stdout_contains("ferris")
        .stdout_matches(&regex);
}

// 2024-07-11T19:30:44+08:00
#[test]
#[cfg(all(unix, not(target_os = "macos")))]
fn test_timestamp_format_iso() {
    let regex =
        Regex::new(" [0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]T[0-9][0-9]:[0-9][0-9]:[0-9][0-9]")
            .unwrap();
    new_ucmd!()
        .arg("--file")
        .arg("last.input.1")
        .arg("--time-format=iso")
        .succeeds()
        .stdout_contains("ferris")
        .stdout_matches(&regex);
}

#[test]
#[cfg(all(unix, not(target_os = "macos")))]
fn test_short_invalid_utmp_file() {
    let (at, mut ucmd) = at_and_ucmd!();
    let file = "testfile";
    // Random bytes
    let data = [
        4, 5, 6, 16, 8, 13, 2, 12, 5, 3, 11, 5, 1, 13, 1, 1, 0, 9, 5, 5, 2, 8, 4,
    ];
    at.write_bytes(file, &data);

    let regex = Regex::new(r"\n\S*\sbegins\s*(Mon|Tue|Wed|Thu|Fri|Sat|Sun)\s*(Jan|Feb|Mar|Apr|May|Jun|Jul|Aug|Sep|Oct|Nov|Dec)\s*[0-9][0-9]?\s*[0-9][0-9]:[0-9][0-9]:[0-9][0-9]\s*[0-9]*")
            .unwrap();

    ucmd.arg(format!("--file={file}"))
        .succeeds()
        .stdout_matches(&regex);
}

#[test]
#[cfg(all(unix, not(target_os = "macos"), not(target_os = "openbsd")))]
fn test_display_hostname_last_column() {
    let output_expected = vec![
        "ferris   tty2         Sat Mar  8 16:29   still logged in  :0",
        "ferris   tty2         Sat Mar  8 16:24 - 16:29 (00:04)    :0",
        "reboot   system boot  Sat Mar  8 16:24   still running    6.8.0-55-generic",
    ];

    let hostlast_arg = "--hostlast";
    let result = new_ucmd!()
        .arg("--file")
        .arg("last.input.1")
        .arg(hostlast_arg)
        .arg("-n")
        .arg("3")
        .succeeds();

    // Keep only the three 1st lines to compare easier with the expected output (so without the information about the begin date of file)
    let output_result: Vec<_> = result.stdout_str().lines().take(3).collect();

    assert_eq!(output_expected, output_result);
}

#[test]
#[cfg(all(unix, not(target_os = "macos"), not(target_os = "openbsd")))]
fn test_since_only_shows_entries_after_time() {
    let expected_entry_time = "16:29";
    let unexpected_entry_time = "16:24";

    let result = new_ucmd!()
        .arg("--file")
        .arg("last.input.1")
        .arg("--since")
        .arg("2025-03-08 16:28")
        .succeeds();

    // The "begins" line after the entries shows the first record, 16:24:36
    let entries = result.stdout_str().split("\n\n").next().unwrap();
    assert!(entries.contains(expected_entry_time));
    assert!(!entries.contains(unexpected_entry_time));
}

#[test]
#[cfg(all(unix, not(target_os = "macos"), not(target_os = "openbsd")))]
fn test_until_only_shows_entries_before_time() {
    let expected_entry_time = "16:24";
    let unexpected_entry_time = "16:29";

    new_ucmd!()
        .arg("--file")
        .arg("last.input.1")
        .arg("--until")
        .arg("2025-03-08 16:28")
        .succeeds()
        .stdout_contains(expected_entry_time)
        .stdout_does_not_contain(unexpected_entry_time);
}

#[test]
#[cfg(all(unix, not(target_os = "macos"), not(target_os = "openbsd")))]
fn test_begins_is_the_first_record_when_records_are_skipped() {
    for args in [&["-n", "1"][..], &["--since", "2025-03-08 16:28"][..]] {
        new_ucmd!()
            .env("TZ", "UTC")
            .arg("--file")
            .arg("last.input.1")
            .args(args)
            .succeeds()
            .stdout_contains("last.input.1 begins Sat Mar  8 16:24:36 2025");
    }
}

/// Write a session of one hour on tty2 that starts at `login`
#[cfg(all(unix, not(target_os = "macos"), not(target_os = "openbsd")))]
fn write_session(at: &uutests::util::AtPath, login: u32) {
    let mut records = vec![];
    // USER_PROCESS and DEAD_PROCESS
    for (ut_type, user, time) in [(7, "ferris", login), (8, "", login + 3600)] {
        let mut record = [0; 384];
        record[0] = ut_type;
        record[8..12].copy_from_slice(b"tty2");
        record[44..44 + user.len()].copy_from_slice(user.as_bytes());
        record[340..344].copy_from_slice(&time.to_le_bytes());
        records.extend(record);
    }
    at.write_bytes("wtmp", &records);
}

// The login, start and end of a session in winter and of one in summer. Whenever
// the tests run, one of them has another offset than the current time.
#[cfg(all(unix, not(target_os = "macos"), not(target_os = "openbsd")))]
const WINTER_AND_SUMMER: [(u32, &str, &str); 2] = [
    (
        1_736_942_400,
        "2025-01-15T07:00:00-05:00",
        "2025-01-15T08:00:00-05:00",
    ),
    (
        1_752_580_800,
        "2025-07-15T08:00:00-04:00",
        "2025-07-15T09:00:00-04:00",
    ),
];

#[test]
#[cfg(all(unix, not(target_os = "macos"), not(target_os = "openbsd")))]
fn test_daylight_saving_time() {
    for (login, start, end) in WINTER_AND_SUMMER {
        let (at, mut ucmd) = at_and_ucmd!();
        write_session(&at, login);

        ucmd.env("TZ", "EST5EDT,M3.2.0,M11.1.0")
            .args(&["--nohostname", "--time-format=iso", "--file=wtmp"])
            .succeeds()
            .stdout_is(format!(
                "ferris   tty2         {start} - {end} (01:00)\n\
                 \nwtmp begins {start}\n"
            ));
    }
}

#[test]
#[cfg(all(unix, not(target_os = "macos"), not(target_os = "openbsd")))]
fn test_since_until_daylight_saving_time() {
    for (login, start, _) in WINTER_AND_SUMMER {
        let (at, mut ucmd) = at_and_ucmd!();
        write_session(&at, login);
        // Without the offset
        let time = &start[..19];

        // Only a record at exactly this time is left
        ucmd.env("TZ", "EST5EDT,M3.2.0,M11.1.0")
            .args(&["--file=wtmp", "--since", time, "--until", time])
            .succeeds()
            .stdout_contains("ferris");
    }
}

#[test]
#[cfg(all(unix, not(target_os = "macos"), not(target_os = "openbsd")))]
fn test_time_zone_behind_utc() {
    // A POSIX TZ string: UTC-6, with no daylight saving time
    new_ucmd!()
        .env("TZ", "CST6")
        .arg("--file")
        .arg("last.input.1")
        .succeeds()
        .stdout_contains("reboot   system boot  6.8.0-55-generic Sat Mar  8 10:24   still running")
        .stdout_contains("last.input.1 begins Sat Mar  8 10:24:36 2025");
}

#[test]
#[cfg(all(unix, not(target_os = "macos"), not(target_os = "openbsd")))]
fn test_timestamp_format_iso_offset_sign() {
    for (tz, time) in [
        ("CST6", "2025-03-08T10:24:36-06:00"),
        ("UTC", "2025-03-08T16:24:36+00:00"),
        ("JST-9", "2025-03-09T01:24:36+09:00"),
    ] {
        new_ucmd!()
            .env("TZ", tz)
            .arg("--file")
            .arg("last.input.1")
            .arg("--time-format=iso")
            .succeeds()
            .stdout_contains(format!(
                "reboot   system boot  6.8.0-55-generic {time}   still running"
            ))
            .stdout_contains(format!("last.input.1 begins {time}"));
    }
}

#[test]
#[cfg(all(unix, not(target_os = "macos")))]
fn test_unknown_time_format_fails() {
    new_ucmd!()
        .args(&["--time-format=bogus", "-f", "/dev/null"])
        .fails()
        .code_is(1)
        .stderr_is("last: unknown time format: bogus\n");
}

#[test]
#[cfg(all(unix, not(target_os = "macos")))]
fn test_missing_file_is_named() {
    new_ucmd!()
        .args(&["-f", "/non/existing/wtmp"])
        .fails()
        .code_is(1)
        .stderr_is("last: cannot open /non/existing/wtmp: No such file or directory\n");
}

// One record in the layout of last.input.1
#[cfg(all(unix, not(target_os = "macos"), not(target_os = "openbsd")))]
fn utmp_record(ut_type: u8, line: &str, user: &str, time: u32) -> Vec<u8> {
    let mut record = vec![0; 384];
    record[0] = ut_type;
    record[8..8 + line.len()].copy_from_slice(line.as_bytes());
    record[44..44 + user.len()].copy_from_slice(user.as_bytes());
    record[340..344].copy_from_slice(&time.to_le_bytes());
    record
}

#[test]
#[cfg(all(unix, not(target_os = "macos"), not(target_os = "openbsd")))]
fn test_crash_before_a_later_shutdown() {
    let (at, mut ucmd) = at_and_ucmd!();
    let records = [
        utmp_record(2, "~", "reboot", 1_741_420_800),
        utmp_record(7, "tty2", "ferris", 1_741_420_860),
        utmp_record(2, "~", "reboot", 1_741_428_000),
        utmp_record(7, "tty2", "ferris", 1_741_428_060),
        utmp_record(1, "~", "shutdown", 1_741_431_600),
    ];
    at.write_bytes("wtmp", &records.concat());

    ucmd.env("TZ", "UTC")
        .args(&["--nohostname", "--file", "wtmp"])
        .succeeds()
        .stdout_is(
            "ferris   tty2         Sat Mar  8 10:01 - down  (00:59)\n\
             reboot   system boot  Sat Mar  8 10:00 - 11:00 (01:00)\n\
             ferris   tty2         Sat Mar  8 08:01 - crash (01:59)\n\
             reboot   system boot  Sat Mar  8 08:00 - crash (02:00)\n\
             \nwtmp begins Sat Mar  8 08:00:00 2025\n",
        );
}

#[test]
#[cfg(all(unix, not(target_os = "macos"), not(target_os = "openbsd")))]
fn test_run_level_0_is_not_a_crash() {
    let (at, mut ucmd) = at_and_ucmd!();
    let mut run_level = utmp_record(1, "~", "runlevel", 1_741_424_400);
    run_level[4] = b'0';
    let records = [
        utmp_record(2, "~", "reboot", 1_741_420_800),
        utmp_record(7, "tty2", "ferris", 1_741_420_860),
        run_level,
        utmp_record(2, "~", "reboot", 1_741_428_000),
        utmp_record(1, "~", "shutdown", 1_741_431_600),
    ];
    at.write_bytes("wtmp", &records.concat());

    ucmd.env("TZ", "UTC")
        .args(&["--nohostname", "--file", "wtmp"])
        .succeeds()
        .stdout_is(
            "reboot   system boot  Sat Mar  8 10:00 - 11:00 (01:00)\n\
             ferris   tty2         Sat Mar  8 08:01 - down  (00:59)\n\
             reboot   system boot  Sat Mar  8 08:00 - 09:00 (01:00)\n\
             \nwtmp begins Sat Mar  8 08:00:00 2025\n",
        );
}

#[test]
#[cfg(all(unix, not(target_os = "macos"), not(target_os = "openbsd")))]
fn test_login_ends_the_previous_session_on_the_tty() {
    let (at, mut ucmd) = at_and_ucmd!();
    let records = [
        utmp_record(7, "pts/0", "alice", 1_741_420_800),
        utmp_record(7, "pts/1", "carol", 1_741_421_400),
        utmp_record(7, "pts/0", "bob", 1_741_424_400),
        utmp_record(8, "pts/0", "", 1_741_428_000),
    ];
    at.write_bytes("wtmp", &records.concat());

    ucmd.env("TZ", "UTC")
        .args(&["--nohostname", "--file", "wtmp"])
        .succeeds()
        .stdout_is(
            "bob      pts/0        Sat Mar  8 09:00 - 10:00 (01:00)\n\
             carol    pts/1        Sat Mar  8 08:10   still logged in\n\
             alice    pts/0        Sat Mar  8 08:00 - 09:00 (01:00)\n\
             \nwtmp begins Sat Mar  8 08:00:00 2025\n",
        );
}

#[test]
#[cfg(all(unix, not(target_os = "macos"), not(target_os = "openbsd")))]
fn test_sessions_without_tty_end_with_their_process() {
    let (at, mut ucmd) = at_and_ucmd!();
    let record = |ut_type, user, pid, time| {
        let mut record = utmp_record(ut_type, "", user, time);
        record[4] = pid;
        record
    };
    let records = [
        record(7, "alice", 1, 1_741_420_800),
        record(7, "bob", 2, 1_741_424_400),
        record(8, "", 1, 1_741_428_000),
        record(8, "", 2, 1_741_431_600),
    ];
    at.write_bytes("wtmp", &records.concat());

    ucmd.env("TZ", "UTC")
        .args(&["--nohostname", "--file", "wtmp"])
        .succeeds()
        .stdout_contains("Sat Mar  8 09:00 - 11:00 (02:00)")
        .stdout_contains("Sat Mar  8 08:00 - 10:00 (02:00)");
}
