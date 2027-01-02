// This file is part of the uutils util-linux package.
//
// For the full copyright and license information, please view the LICENSE
// file that was distributed with this source code.

use uutests::{at_and_ucmd, new_ucmd};

#[test]
fn test_invalid_arg() {
    new_ucmd!().arg("--definitely-invalid").fails().code_is(1);
}

#[test]
fn test_kmsg_nonexistent_file() {
    new_ucmd!()
        .arg("--kmsg-file")
        .arg("definitely-nonexistent-file")
        .fails()
        .code_is(1)
        .no_stdout()
        .stderr_is("dmesg: cannot open definitely-nonexistent-file: No such file or directory\n");
}

#[test]
fn test_kmsg_json() {
    new_ucmd!()
        .arg("--kmsg-file")
        .arg("kmsg.input")
        .arg("--json")
        .succeeds()
        .no_stderr()
        .stdout_is_templated_fixture("test_kmsg_json.expected", &[("\r\n", "\n")]);
}

#[test]
fn test_kmsg_additional_fields() {
    let (at, mut ucmd) = at_and_ucmd!();
    at.write(
        "kmsg",
        "6,1,1000000,-,caller=T1;thread\n\0\
         6,2,2000000,-,foo=bar;unknown field\n\0\
         6,3,3000000,-,foo=bar,baz=1;two fields\n\0",
    );
    ucmd.arg("--kmsg-file").arg("kmsg").succeeds().stdout_only(
        "[    1.000000] thread\n[    2.000000] unknown field\n[    3.000000] two fields\n",
    );
}

#[test]
fn test_kmsg_time_format_delta() {
    test_kmsg_time_format("delta");
}

#[test]
fn test_kmsg_time_format_reltime() {
    test_kmsg_time_format("reltime");
}

#[test]
fn test_kmsg_time_format_ctime() {
    test_kmsg_time_format("ctime");
}

#[test]
fn test_kmsg_time_format_notime() {
    test_kmsg_time_format("notime");
}

#[test]
fn test_kmsg_time_format_iso() {
    test_kmsg_time_format("iso");
}

#[test]
fn test_kmsg_time_format_raw() {
    test_kmsg_time_format("raw");
}

fn test_kmsg_time_format(format: &str) {
    let time_format_arg = format!("--time-format={format}");
    let expected_output = format!("test_kmsg_time_format_{format}.expected");
    new_ucmd!()
        .arg("--kmsg-file")
        .arg("kmsg.input.1")
        .arg(time_format_arg)
        .succeeds()
        .no_stderr()
        .stdout_is_templated_fixture(expected_output, &[("\r\n", "\n")]);
}

#[test]
fn test_kmsg_many_skipped_records() {
    let (at, mut ucmd) = at_and_ucmd!();
    let skipped = "\0".repeat(200_000);
    at.write(
        "kmsg",
        &format!("6,1,1000000,-;first\n\0{skipped}6,2,2000000,-;last\n\0"),
    );
    ucmd.arg("--kmsg-file")
        .arg("kmsg")
        .succeeds()
        .no_stderr()
        .stdout_is("[    1.000000] first\n[    2.000000] last\n");
}

#[test]
fn test_invalid_time_format() {
    new_ucmd!()
        .arg("--time-format=definitely-invalid")
        .fails()
        .code_is(1)
        .stderr_only("dmesg: unknown time format: definitely-invalid\n");
}

#[test]
fn test_filter_facility() {
    let facilities = [
        "kern", "user", "mail", "daemon", "auth", "syslog", "lpr", "news", "uucp", "cron",
        "authpriv", "ftp", "local0", "local1", "local2", "local3", "local4", "local5", "local6",
        "local7",
    ];
    for facility in facilities {
        let facility_filter_arg = format!("--facility={facility}");
        let mut cmd = new_ucmd!();
        let result = cmd
            .arg("--kmsg-file")
            .arg("kmsg.input")
            .arg(facility_filter_arg)
            .succeeds();
        let stdout = result.no_stderr().stdout_str();
        assert_eq!(stdout.lines().count(), 8);
        let expected = format!("LOG_{}", facility.to_uppercase());
        stdout
            .lines()
            .for_each(|line| assert!(line.contains(&expected)));
    }
}

#[test]
fn test_filter_levels() {
    let levels = [
        "emerg", "alert", "crit", "err", "warn", "notice", "info", "debug",
    ];
    for level in levels {
        let level_filter_arg = format!("--level={level}");
        let mut cmd = new_ucmd!();
        let result = cmd
            .arg("--kmsg-file")
            .arg("kmsg.input")
            .arg(level_filter_arg)
            .succeeds();
        let stdout = result.no_stderr().stdout_str();
        assert_eq!(stdout.lines().count(), 20);
        let expected = format!("LOG_{}", level.to_uppercase());
        stdout
            .lines()
            .for_each(|line| assert!(line.contains(&expected)));
    }
}

#[test]
fn test_invalid_facility_argument() {
    new_ucmd!()
        .arg("--facility=definitely-invalid")
        .fails()
        .code_is(1)
        .stderr_only("dmesg: unknown facility 'definitely-invalid'\n");
}

#[test]
fn test_invalid_level_argument() {
    new_ucmd!()
        .arg("--level=definitely-invalid")
        .fails()
        .code_is(1)
        .stderr_only("dmesg: unknown level 'definitely-invalid'\n");
}

#[test]
fn test_filter_multiple() {
    let mut cmd = new_ucmd!();
    let result = cmd
        .arg("--kmsg-file")
        .arg("kmsg.input")
        .arg("--facility=kern,user")
        .arg("--level=emerg,alert")
        .succeeds();
    let stdout = result.no_stderr().stdout_str();
    assert_eq!(stdout.lines().count(), 4);
    stdout.lines().for_each(|line| {
        assert!(
            (line.contains("LOG_KERN") || line.contains("LOG_USER"))
                && (line.contains("LOG_EMERG") || line.contains("LOG_ALERT"))
        )
    });
}

#[test]
fn test_since_until() {
    new_ucmd!()
        .arg("--kmsg-file")
        .arg("kmsg.input")
        .arg("--since=2024-11-19 17:47:32 +0700")
        .arg("--until=2024-11-19 18:55:52 +0700")
        .succeeds()
        .no_stderr()
        .stdout_is_templated_fixture("test_since_until.expected", &[("\r\n", "\n")]);
}

#[test]
fn test_since_until_invalid_time() {
    let options = ["--since", "--until"];
    for option in options {
        new_ucmd!()
            .arg(format!("{option}=definitely-invalid"))
            .fails()
            .stderr_only("dmesg: invalid time value \"definitely-invalid\"\n");
    }
}

const KMSG_MIXED: &str = "kmsg.input.2";

fn mixed(args: &[&str]) -> uutests::util::CmdResult {
    new_ucmd!()
        .arg("--kmsg-file")
        .arg(KMSG_MIXED)
        .args(args)
        .succeeds()
}

#[test]
fn test_kmsg_unescapes_hex_sequences() {
    mixed(&[]).no_stderr().stdout_is(
        "[    0.000000] kernel\ttab\n\
             [    1.500000] mail crit\n\
             [    2.000000] daemon err back\\slash\n\
             [    2.500000] user warn\n\
             [    3.000000] kernel info\n",
    );
}

#[test]
fn test_notime_short_option() {
    mixed(&["-t"])
        .no_stderr()
        .stdout_is("kernel\ttab\nmail crit\ndaemon err back\\slash\nuser warn\nkernel info\n");
}

#[test]
fn test_decode() {
    for option in ["-x", "--decode"] {
        mixed(&[option]).no_stderr().stdout_is(
            "kern  :notice: [    0.000000] kernel\ttab\n\
             mail  :crit  : [    1.500000] mail crit\n\
             daemon:err   : [    2.000000] daemon err back\\slash\n\
             user  :warn  : [    2.500000] user warn\n\
             kern  :info  : [    3.000000] kernel info\n",
        );
    }
}

#[test]
fn test_decode_with_notime() {
    mixed(&["-x", "-t"])
        .no_stderr()
        .stdout_contains("kern  :notice: kernel\ttab\n");
}

#[test]
fn test_raw() {
    for option in ["-r", "--raw"] {
        mixed(&[option]).no_stderr().stdout_is(
            "<5>[    0.000000] kernel\ttab\n\
             <18>[    1.500000] mail crit\n\
             <27>[    2.000000] daemon err back\\slash\n\
             <12>[    2.500000] user warn\n\
             <6>[    3.000000] kernel info\n",
        );
    }
}

#[test]
fn test_raw_is_exclusive() {
    for (option, message) in [
        ("-x", "--raw --decode"),
        ("-t", "--raw --notime"),
        ("-T", "--ctime --raw"),
        ("-e", "--reltime --raw"),
        ("-d", "--show-delta --raw"),
    ] {
        new_ucmd!()
            .args(&["--kmsg-file", KMSG_MIXED, "-r", option])
            .fails()
            .code_is(1)
            .stderr_only(format!("dmesg: mutually exclusive arguments: {message}\n"));
    }
}

#[test]
fn test_kernel_and_userspace() {
    mixed(&["-k", "-t"])
        .no_stderr()
        .stdout_is("kernel\ttab\nkernel info\n");
    mixed(&["-u", "-t"])
        .no_stderr()
        .stdout_is("mail crit\ndaemon err back\\slash\nuser warn\n");
    mixed(&["-k", "-u", "-t"])
        .no_stderr()
        .stdout_is("kernel\ttab\nmail crit\ndaemon err back\\slash\nuser warn\nkernel info\n");
}

#[test]
fn test_reserved_and_local_facilities() {
    let dmesg = |args: &[&str]| {
        new_ucmd!()
            .args(&["-K", "kmsg.input.4", "-t"])
            .args(args)
            .succeeds()
    };
    dmesg(&["-u"])
        .no_stderr()
        .stdout_is("res0 err\nlocal0 err\nlocal7 debug\n");
    for facility in ["12", "res0"] {
        dmesg(&["-f", facility]).no_stderr().stdout_is("res0 err\n");
    }
    for facility in ["16", "local0"] {
        dmesg(&["-f", facility])
            .no_stderr()
            .stdout_is("local0 err\n");
    }
    dmesg(&["-f", "23"]).no_stderr().stdout_is("local7 debug\n");
}

#[test]
fn test_show_delta() {
    mixed(&["-d"]).no_stderr().stdout_is(
        "[    0.000000 <    0.000000>] kernel\ttab\n\
         [    1.500000 <    0.000000>] mail crit\n\
         [    2.000000 <    0.500000>] daemon err back\\slash\n\
         [    2.500000 <    0.500000>] user warn\n\
         [    3.000000 <    0.500000>] kernel info\n",
    );
    mixed(&["-t", "-d"])
        .no_stderr()
        .stdout_contains("[<    0.500000>] user warn\n");
}

#[test]
fn test_last_time_option_wins() {
    mixed(&["-T", "-t"])
        .no_stderr()
        .stdout_contains("kernel\ttab\nmail crit\n");
    mixed(&["-t", "--time-format=raw"])
        .no_stderr()
        .stdout_contains("[    1.500000] mail crit\n");
}

#[test]
fn test_numeric_levels_and_facilities() {
    mixed(&["-l", "0"]).no_stderr().no_stdout();
    mixed(&["-l", "2,3", "-t"])
        .no_stderr()
        .stdout_is("mail crit\ndaemon err back\\slash\n");
    mixed(&["-l", "crit,3", "-t"])
        .no_stderr()
        .stdout_is("mail crit\ndaemon err back\\slash\n");
    mixed(&["-f", "3", "-t"])
        .no_stderr()
        .stdout_is("daemon err back\\slash\n");
    new_ucmd!()
        .args(&["-l", "8"])
        .fails()
        .code_is(1)
        .stderr_only("dmesg: unknown level '8'\n");
    new_ucmd!()
        .args(&["-f", "24"])
        .fails()
        .code_is(1)
        .stderr_only("dmesg: unknown facility '24'\n");
}

#[test]
fn test_json_decode() {
    mixed(&["-J", "-x", "-l", "crit"])
        .no_stderr()
        .stdout_contains("\"fac\": \"mail\",\n         \"pri\": \"crit\",");
    mixed(&["-J", "-l", "crit"])
        .no_stderr()
        .stdout_contains("\"pri\": 18,");
}

#[test]
fn test_unprintable_stays_escaped() {
    new_ucmd!()
        .args(&["-K", "kmsg.input.3", "-t"])
        .succeeds()
        .no_stderr()
        .stdout_is(
            "zero a\nzero b\none us\n\
             esc \\x1b[0m \\x7f \\xZZ \\x4 \\x41 \\xff end\\x\n\
             c1 \\xc2\\x9b end\n",
        );
}

#[test]
fn test_delta_stays_zero_while_timestamps_are_zero() {
    new_ucmd!()
        .args(&["-K", "kmsg.input.3", "-d"])
        .succeeds()
        .no_stderr()
        .stdout_contains("[    0.000001 <    0.000000>] one us\n")
        .stdout_contains("[    1.000001 <    1.000000>] esc");
    new_ucmd!()
        .args(&["-K", "kmsg.input.3", "-e", "-d"])
        .succeeds()
        .no_stderr()
        .stdout_contains("[<    0.000000>] one us\n");
}

#[test]
fn test_repeated_flags_and_signed_numbers() {
    mixed(&["-x", "-x", "-k", "-k", "-d", "-d"])
        .no_stderr()
        .stdout_is(
            "kern  :notice: [    0.000000 <    0.000000>] kernel\ttab\n\
             kern  :info  : [    3.000000 <    0.000000>] kernel info\n",
        );
    mixed(&["-r", "-r", "-u", "-u"]).no_stderr().stdout_is(
        "<18>[    1.500000] mail crit\n\
         <27>[    2.000000] daemon err back\\slash\n\
         <12>[    2.500000] user warn\n",
    );
    new_ucmd!()
        .args(&["-f", "+3"])
        .fails()
        .code_is(1)
        .stderr_only("dmesg: unknown facility '+3'\n");
}
