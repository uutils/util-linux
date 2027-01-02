// This file is part of the uutils util-linux package.
//
// For the full copyright and license information, please view the LICENSE
// file that was distributed with this source code.

use uutests::{new_ucmd, util::TestScenario};

const SORTED: &str = "Apple\napple pie\nbanana\nBanana split\ncherry\ncherry-pie\n";

fn scene_with(name: &str, content: &str) -> TestScenario {
    let scene = TestScenario::new("look");
    scene.fixtures.write(name, content);
    scene
}

#[test]
fn test_invalid_arg() {
    new_ucmd!().arg("--definitely-invalid").fails().code_is(1);
}

#[test]
fn test_prefix_match() {
    let scene = scene_with("words", "apple\napricot\nbanana\ncherry\ncherry-pie\n");
    scene
        .ucmd()
        .args(&["ap", "words"])
        .succeeds()
        .stdout_only("apple\napricot\n");
    scene
        .ucmd()
        .args(&["cherry", "words"])
        .succeeds()
        .stdout_only("cherry\ncherry-pie\n");
}

#[test]
fn test_no_match_exits_1() {
    let scene = scene_with("words", "apple\nbanana\n");
    for string in ["zzz", "aa", "applex"] {
        scene
            .ucmd()
            .args(&[string, "words"])
            .fails()
            .code_is(1)
            .no_output();
    }
}

#[test]
fn test_empty_string_matches_everything() {
    scene_with("words", SORTED)
        .ucmd()
        .args(&["", "words"])
        .succeeds()
        .stdout_only(SORTED);
}

#[test]
fn test_case_is_significant_unless_ignored() {
    // "Apple" sorts before "apple pie" and "banana" before "Banana split" only
    // when case is folded, so the unfolded search misses on this file.
    let scene = scene_with("words", SORTED);
    scene.ucmd().args(&["app", "words"]).fails().code_is(1);
    scene
        .ucmd()
        .args(&["-f", "app", "words"])
        .succeeds()
        .stdout_only("Apple\napple pie\n");
    scene
        .ucmd()
        .args(&["--ignore-case", "BAN", "words"])
        .succeeds()
        .stdout_only("banana\nBanana split\n");
}

#[test]
fn test_unsorted_file_follows_the_binary_search() {
    // Like the reference, an unsorted file is not scanned line by line: only
    // the last line is found here.
    let scene = scene_with("words", "delta\nalpha\ncharlie\nbravo\necho\n");
    for string in ["delta", "alpha", "charlie", "bravo"] {
        scene.ucmd().args(&[string, "words"]).fails().code_is(1);
    }
    scene
        .ucmd()
        .args(&["echo", "words"])
        .succeeds()
        .stdout_only("echo\n");
}

#[test]
fn test_alphanum() {
    let scene = scene_with("words", "a-b\nab\nb c\nb\tc\nbd");
    scene
        .ucmd()
        .args(&["-d", "ab", "words"])
        .succeeds()
        .stdout_only("a-b\nab\n");
    scene
        .ucmd()
        .args(&["--alphanum", "a-b", "words"])
        .succeeds()
        .stdout_only("a-b\nab\n");
    scene.ucmd().args(&["-d", "bc", "words"]).fails().code_is(1);
}

#[test]
fn test_terminate() {
    let scene = scene_with("words", "a\napple\napricot\n");
    // The string is cut after the first terminator: "apple" becomes "ap".
    scene
        .ucmd()
        .args(&["-t", "p", "apple", "words"])
        .succeeds()
        .stdout_only("apple\napricot\n");
    scene
        .ucmd()
        .args(&["--terminate", "a", "apple", "words"])
        .succeeds()
        .stdout_only("a\napple\napricot\n");
    // Only the first character of the terminator counts, and an empty one is none.
    scene
        .ucmd()
        .args(&["-t", "ab", "apple", "words"])
        .succeeds()
        .stdout_only("a\napple\napricot\n");
    scene
        .ucmd()
        .args(&["-t", "", "apple", "words"])
        .succeeds()
        .stdout_only("apple\n");
}

#[test]
fn test_last_line_without_newline() {
    let scene = scene_with("words", "ab\nbd");
    scene
        .ucmd()
        .args(&["b", "words"])
        .succeeds()
        .stdout_only("bd");
}

#[test]
fn test_options_after_the_string() {
    scene_with("words", SORTED)
        .ucmd()
        .args(&["app", "-f", "words"])
        .succeeds()
        .stdout_only("Apple\napple pie\n");
}

#[test]
fn test_string_that_looks_like_an_option() {
    scene_with("words", "-x\n-y\nz\n")
        .ucmd()
        .args(&["--", "-x", "words"])
        .succeeds()
        .stdout_only("-x\n");
    scene_with("words", "-\n-x\nz\n")
        .ucmd()
        .args(&["-", "words"])
        .succeeds()
        .stdout_only("-\n-x\n");
}

#[test]
fn test_bad_usage() {
    let usage = "look: bad usage\nTry 'look --help' for more information.\n";
    new_ucmd!().fails().code_is(1).stderr_only(usage);
    new_ucmd!().arg("-f").fails().code_is(1).stderr_only(usage);
    let scene = scene_with("one", "a\n");
    scene.fixtures.write("two", "b\n");
    scene
        .ucmd()
        .args(&["a", "one", "two"])
        .fails()
        .code_is(1)
        .stderr_only(usage);
}

#[test]
fn test_missing_empty_and_directory_files() {
    let scene = scene_with("empty", "");
    scene.fixtures.mkdir("dir");
    // The reasons come from the operating system, which words them
    // differently on Windows.
    #[cfg(unix)]
    let missing = "look: missing: No such file or directory\n";
    #[cfg(not(unix))]
    let missing = "look: missing: ";
    scene
        .ucmd()
        .args(&["a", "missing"])
        .fails()
        .code_is(1)
        .stderr_contains(missing);
    scene
        .ucmd()
        .args(&["a", "empty"])
        .fails()
        .code_is(1)
        .stderr_only("look: empty: Invalid argument\n");
    // Windows cannot open a directory at all.
    #[cfg(unix)]
    let expected = "look: dir: No such device\n";
    #[cfg(not(unix))]
    let expected = "look: dir: ";
    scene
        .ucmd()
        .args(&["a", "dir"])
        .fails()
        .code_is(1)
        .no_stdout()
        .stderr_contains(expected);
}

#[test]
fn test_non_ascii_bytes_are_compared_as_bytes() {
    let scene = scene_with("words", "cafe\ncafé\ncafé au lait\nÉcole\nécole\n");
    scene
        .ucmd()
        .args(&["café", "words"])
        .succeeds()
        .stdout_only("café\ncafé au lait\n");
    // Case folding only applies to ASCII letters.
    scene
        .ucmd()
        .args(&["-f", "É", "words"])
        .succeeds()
        .stdout_only("École\n");
}

#[test]
fn test_wordlist_environment_variable() {
    let scene = scene_with("list", "Banana\nbanana\ncherry\n");
    // Without a file operand the dictionary is compared with -d and -f.
    scene
        .ucmd()
        .env("WORDLIST", "list")
        .arg("BAN")
        .succeeds()
        .stdout_only("Banana\nbanana\n");
}

#[test]
fn test_repeated_options() {
    let scene = scene_with("words", SORTED);
    scene
        .ucmd()
        .args(&["-ff", "-t", "z", "-t", "p", "APP", "words"])
        .succeeds()
        .stdout_only("Apple\napple pie\n");
}

#[test]
#[cfg(target_os = "linux")]
fn test_files_without_a_size_are_refused() {
    for file in ["/dev/zero", "/dev/null"] {
        new_ucmd!()
            .args(&["a", file])
            .fails()
            .code_is(1)
            .stderr_only(format!("look: {file}: Invalid argument\n"));
    }
}
