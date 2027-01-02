// This file is part of the uutils util-linux package.
//
// For the full copyright and license information, please view the LICENSE
// file that was distributed with this source code.

use std::path::{Path, PathBuf};
use uutests::new_ucmd;

fn write_file_content(dir: &Path, name: &str, content: &str) {
    std::fs::create_dir_all(dir).unwrap();
    std::fs::write(dir.join(name), content).unwrap();
}

fn sysmem_dir(sysroot: &Path) -> PathBuf {
    sysroot
        .join("sys")
        .join("devices")
        .join("system")
        .join("memory")
}

const MEMORY_BLOCK_IDS: [usize; 125] = [
    0, 1, 100, 101, 102, 103, 104, 105, 106, 107, 108, 109, 110, 111, 112, 113, 114, 115, 116, 117,
    118, 119, 120, 121, 122, 123, 124, 125, 126, 127, 128, 129, 130, 131, 132, 133, 134, 135, 136,
    137, 138, 139, 140, 141, 142, 143, 144, 145, 146, 147, 148, 149, 2, 3, 32, 33, 34, 35, 36, 37,
    38, 39, 4, 40, 41, 42, 43, 44, 45, 46, 47, 48, 49, 5, 50, 51, 52, 53, 54, 55, 56, 57, 58, 59,
    6, 60, 61, 62, 63, 64, 65, 66, 67, 68, 69, 70, 71, 72, 73, 74, 75, 76, 77, 78, 79, 80, 81, 82,
    83, 84, 85, 86, 87, 88, 89, 90, 91, 92, 93, 94, 95, 96, 97, 98, 99,
];

struct TestSysMemory {
    sysroot: tempfile::TempDir,
}

/// Builds up a fake /sys/devices/system/memory filesystem.
///
/// /sys/devices/system/memory/block_size_bytes
/// /sys/devices/system/memory/memoryXX/removable
/// /sys/devices/system/memory/memoryXX/state
/// /sys/devices/system/memory/memoryXX/valid_zones
/// /sys/devices/system/memory/memoryXX/node0/ (folder)
///
/// And removes it automatically after the reference is dropped.
impl TestSysMemory {
    fn new() -> Self {
        let sysroot = tempfile::tempdir().unwrap();
        let sysmem = sysmem_dir(sysroot.path());
        write_file_content(&sysmem, "block_size_bytes", "8000000\n");

        for i in MEMORY_BLOCK_IDS {
            let block_dir = sysmem.join(format!("memory{i}"));
            write_file_content(&block_dir, "removable", "1\n");
            write_file_content(&block_dir, "state", "online\n");
            let valid_zone = match i {
                0 => "none\n",
                1..=6 => "DMA32\n",
                _ => "Normal\n",
            };
            write_file_content(&block_dir, "valid_zones", valid_zone);
            let node_dir = block_dir.join("node0");
            write_file_content(&node_dir, ".gitkeep", "");
        }

        TestSysMemory { sysroot }
    }

    /// Returns the directory of memory block `block`.
    fn block_dir(&self, block: usize) -> PathBuf {
        sysmem_dir(self.sysroot.path()).join(format!("memory{block}"))
    }

    /// Writes the attribute file `name` of memory block `block`, or removes it
    /// if `content` is `None`.
    fn set_block_attr(&self, block: usize, name: &str, content: Option<&str>) {
        let block_dir = self.block_dir(block);
        match content {
            Some(content) => write_file_content(&block_dir, name, content),
            None => std::fs::remove_file(block_dir.join(name)).unwrap(),
        }
    }
}

fn sysroot_test_with_args(test_root: &TestSysMemory, expected_output: &str, args: &[&str]) {
    let mut cmd = new_ucmd!();
    cmd.arg("-s").arg(test_root.sysroot.path());
    for arg in args {
        cmd.arg(arg);
    }
    cmd.succeeds()
        .no_stderr()
        .stdout_is_templated_fixture(expected_output, &[("\r\n", "\n")]);
}

#[test]
fn test_invalid_arg() {
    new_ucmd!().arg("--definitely-invalid").fails().code_is(1);
}

#[test]
fn test_missing_sysmem() {
    let sysroot = tempfile::tempdir().unwrap();
    new_ucmd!()
        .arg("-s")
        .arg(sysroot.path())
        .fails()
        .code_is(1)
        .no_stdout()
        .stderr_is("lsmem: cannot open /sys/devices/system/memory: No such file or directory\n");
}

#[test]
fn test_missing_and_invalid_block_size_bytes() {
    let sysroot = tempfile::tempdir().unwrap();
    let sysmem = sysmem_dir(sysroot.path());
    std::fs::create_dir_all(&sysmem).unwrap();

    new_ucmd!()
        .arg("-s")
        .arg(sysroot.path())
        .fails()
        .code_is(1)
        .no_stdout()
        .stderr_is("lsmem: This system does not support memory blocks\n");

    write_file_content(&sysmem, "block_size_bytes", "not-hex\n");
    new_ucmd!()
        .arg("-s")
        .arg(sysroot.path())
        .fails()
        .code_is(1)
        .no_stdout()
        .stderr_is("lsmem: failed to read memory block size\n");
}

#[test]
fn test_empty_sysmem_and_non_numeric_memory_entries() {
    let sysroot = tempfile::tempdir().unwrap();
    let sysmem = sysmem_dir(sysroot.path());
    write_file_content(&sysmem, "block_size_bytes", "8000000\n");
    std::fs::create_dir(sysmem.join("memory")).unwrap();
    std::fs::create_dir(sysmem.join("memory_foo")).unwrap();
    std::fs::create_dir(sysmem.join("memory+1")).unwrap();

    // No valid memory<N> entries means Failed to read, not a panic.
    new_ucmd!()
        .arg("-s")
        .arg(sysroot.path())
        .fails()
        .code_is(1)
        .no_stdout()
        .stderr_contains("Failed to read");

    // Once a valid memory0 exists, the non-numeric entries are skipped.
    let block0 = sysmem.join("memory0");
    write_file_content(&block0, "state", "online\n");
    write_file_content(&block0, "removable", "1\n");
    new_ucmd!()
        .arg("-s")
        .arg(sysroot.path())
        .args(&["-o", "BLOCK,STATE", "--summary=never"])
        .succeeds()
        .no_stderr()
        .stdout_is("BLOCK  STATE\n    0 online\n");
}

#[cfg(unix)]
#[test]
fn test_unreadable_block_directory() {
    use std::os::unix::fs::PermissionsExt;

    let test_root = TestSysMemory::new();
    let block_dir = test_root.block_dir(40);
    std::fs::set_permissions(&block_dir, std::fs::Permissions::from_mode(0o000)).unwrap();

    // Skip if running as root where mode 000 is still readable.
    let result = if std::fs::read_dir(&block_dir).is_err() {
        Some(new_ucmd!().arg("-s").arg(test_root.sysroot.path()).run())
    } else {
        None
    };

    // Restore permissions before asserting so TempDir cleanup always succeeds.
    std::fs::set_permissions(&block_dir, std::fs::Permissions::from_mode(0o755)).unwrap();

    if let Some(res) = result {
        res.failure()
            .code_is(1)
            .no_stdout()
            .stderr_is("lsmem: Failed to open memory40: Permission denied\n");
    }
}

#[test]
fn test_columns_json() {
    let test_root = TestSysMemory::new();
    sysroot_test_with_args(
        &test_root,
        "test_lsmem_columns_json.expected",
        &["-o", "block,size", "-J"],
    );
}

#[test]
fn test_columns_pairs() {
    let test_root = TestSysMemory::new();
    sysroot_test_with_args(
        &test_root,
        "test_lsmem_columns_pairs.expected",
        &["-o", "block,size", "-P"],
    );
}

#[test]
fn test_columns_raw() {
    let test_root = TestSysMemory::new();
    sysroot_test_with_args(
        &test_root,
        "test_lsmem_columns_raw.expected",
        &["-o", "block,size", "-r"],
    );
}

#[test]
fn test_columns_table() {
    let test_root = TestSysMemory::new();
    sysroot_test_with_args(
        &test_root,
        "test_lsmem_columns_table.expected",
        &["-o", "block,size"],
    );
}

#[test]
fn test_json() {
    let test_root = TestSysMemory::new();
    sysroot_test_with_args(&test_root, "test_lsmem_json.expected", &["-J"]);
}

#[test]
fn test_json_all() {
    let test_root = TestSysMemory::new();
    sysroot_test_with_args(&test_root, "test_lsmem_json_all.expected", &["-J", "-a"]);
}

#[test]
fn test_json_bytes() {
    let test_root = TestSysMemory::new();
    sysroot_test_with_args(&test_root, "test_lsmem_json_bytes.expected", &["-J", "-b"]);
}

#[test]
fn test_json_output_all() {
    // NODE is a JSON number, like SIZE with --bytes.
    let test_root = TestSysMemory::new();
    sysroot_test_with_args(
        &test_root,
        "test_lsmem_json_output_all.expected",
        &["-J", "--output-all"],
    );
}

#[test]
fn test_json_empty_zones() {
    let test_root = TestSysMemory::new();
    test_root.set_block_attr(0, "valid_zones", None);
    new_ucmd!()
        .arg("-s")
        .arg(test_root.sysroot.path())
        .args(&["-o", "BLOCK,ZONES", "-J"])
        .succeeds()
        .no_stderr()
        .stdout_contains("\"zones\": null");
}

#[test]
fn test_json_noheadings() {
    let test_root = TestSysMemory::new();
    sysroot_test_with_args(
        &test_root,
        "test_lsmem_json_noheadings.expected",
        &["-J", "-n"],
    );
}

#[test]
fn test_node_missing() {
    // Without any node entry, NODE is empty (null in JSON).
    let test_root = TestSysMemory::new();
    for i in MEMORY_BLOCK_IDS {
        std::fs::remove_dir_all(test_root.block_dir(i).join("node0")).unwrap();
    }
    new_ucmd!()
        .arg("-s")
        .arg(test_root.sysroot.path())
        .args(&["-o", "BLOCK,NODE", "-P"])
        .succeeds()
        .no_stderr()
        .stdout_is(concat!(
            "BLOCK=\"0-6\" NODE=\"\"\n",
            "BLOCK=\"32-149\" NODE=\"\"\n",
        ));
    new_ucmd!()
        .arg("-s")
        .arg(test_root.sysroot.path())
        .args(&["-o", "BLOCK,NODE", "-J"])
        .succeeds()
        .no_stderr()
        .stdout_contains("\"node\": null");
}

#[test]
fn test_node_missing_for_some_blocks() {
    // If any block has a node, blocks without one are shown with node -1.
    let test_root = TestSysMemory::new();
    std::fs::remove_dir_all(test_root.block_dir(40).join("node0")).unwrap();
    new_ucmd!()
        .arg("-s")
        .arg(test_root.sysroot.path())
        .args(&["-o", "BLOCK,NODE", "--summary=never"])
        .succeeds()
        .no_stderr()
        .stdout_is(concat!(
            " BLOCK NODE\n",
            "   0-6    0\n",
            " 32-39    0\n",
            "    40   -1\n",
            "41-149    0\n",
        ));
}

#[test]
fn test_node_entries_without_number() {
    // Entries starting with "node" but not followed by only digits are skipped
    // ("node+1" would otherwise parse as 1).
    let test_root = TestSysMemory::new();
    let block_dir = test_root.block_dir(40);
    std::fs::remove_dir_all(block_dir.join("node0")).unwrap();
    std::fs::create_dir(block_dir.join("node")).unwrap();
    std::fs::create_dir(block_dir.join("nodex")).unwrap();
    std::fs::create_dir(block_dir.join("node+1")).unwrap();
    new_ucmd!()
        .arg("-s")
        .arg(test_root.sysroot.path())
        .args(&["-o", "BLOCK,NODE", "--summary=never"])
        .succeeds()
        .no_stderr()
        .stdout_is(concat!(
            " BLOCK NODE\n",
            "   0-6    0\n",
            " 32-39    0\n",
            "    40   -1\n",
            "41-149    0\n",
        ));
}

#[cfg(unix)]
#[test]
fn test_node_dangling_symlink() {
    // In sysfs and util-linux --sysroot dumps, node<N> is often a dangling
    // symlink (e.g. ../../node/node0) and must still be recognized.
    let test_root = TestSysMemory::new();
    for i in MEMORY_BLOCK_IDS {
        let node = test_root.block_dir(i).join("node0");
        std::fs::remove_dir_all(&node).unwrap();
        std::os::unix::fs::symlink("../../node/node0", &node).unwrap();
    }
    new_ucmd!()
        .arg("-s")
        .arg(test_root.sysroot.path())
        .args(&["-o", "BLOCK,NODE", "--summary=never"])
        .succeeds()
        .no_stderr()
        .stdout_is(concat!(" BLOCK NODE\n", "   0-6    0\n", "32-149    0\n",));
}

#[test]
fn test_output_append() {
    // A list starting with '+' is appended to the default columns.
    let test_root = TestSysMemory::new();
    new_ucmd!()
        .arg("-s")
        .arg(test_root.sysroot.path())
        .args(&["-o", "+node,zones", "-r"])
        .succeeds()
        .no_stderr()
        .stdout_is(concat!(
            "RANGE SIZE STATE REMOVABLE BLOCK NODE ZONES\n",
            "0x0000000000000000-0x0000000007ffffff 128M online yes 0 0 None\n",
            "0x0000000008000000-0x0000000037ffffff 768M online yes 1-6 0 DMA32\n",
            "0x0000000100000000-0x00000004afffffff 14.8G online yes 32-149 0 Normal\n",
        ));
}

#[test]
fn test_output_all_append() {
    // With --output-all (in either order), '+' appends and no '+' replaces.
    let test_root = TestSysMemory::new();
    let expected = concat!(
        "RANGE SIZE STATE REMOVABLE BLOCK NODE ZONES NODE\n",
        "0x0000000000000000-0x0000000007ffffff 128M online yes 0 0 None 0\n",
        "0x0000000008000000-0x0000000037ffffff 768M online yes 1-6 0 DMA32 0\n",
        "0x0000000100000000-0x00000004afffffff 14.8G online yes 32-149 0 Normal 0\n",
    );
    for args in [
        ["--output-all", "-o", "+NODE", "-r"],
        ["-o", "+NODE", "--output-all", "-r"],
    ] {
        new_ucmd!()
            .arg("-s")
            .arg(test_root.sysroot.path())
            .args(&args)
            .succeeds()
            .no_stderr()
            .stdout_is(expected);
    }
    new_ucmd!()
        .arg("-s")
        .arg(test_root.sysroot.path())
        .args(&["--output-all", "-o", "BLOCK", "-r"])
        .succeeds()
        .no_stderr()
        .stdout_is("BLOCK\n0-6\n32-149\n");
}

#[test]
fn test_output_unknown_column() {
    // util-linux reports the rest of the list starting at the unknown column.
    let test_root = TestSysMemory::new();
    new_ucmd!()
        .arg("-s")
        .arg(test_root.sysroot.path())
        .args(&["-o", "foo,RANGE"])
        .fails()
        .code_is(1)
        .no_stdout()
        .stderr_is("lsmem: unknown column: foo,RANGE\n");
    new_ucmd!()
        .arg("-s")
        .arg(test_root.sysroot.path())
        .args(&["-o", "+foo"])
        .fails()
        .code_is(1)
        .no_stdout()
        .stderr_is("lsmem: unknown column: foo\n");
}

#[test]
fn test_pairs() {
    let test_root = TestSysMemory::new();
    sysroot_test_with_args(&test_root, "test_lsmem_pairs.expected", &["-P"]);
}

#[test]
fn test_pairs_all() {
    let test_root = TestSysMemory::new();
    sysroot_test_with_args(&test_root, "test_lsmem_pairs_all.expected", &["-P", "-a"]);
}

#[test]
fn test_pairs_bytes() {
    let test_root = TestSysMemory::new();
    sysroot_test_with_args(&test_root, "test_lsmem_pairs_bytes.expected", &["-P", "-b"]);
}

#[test]
fn test_pairs_noheadings() {
    let test_root = TestSysMemory::new();
    sysroot_test_with_args(
        &test_root,
        "test_lsmem_pairs_noheadings.expected",
        &["-P", "-n"],
    );
}

#[test]
fn test_raw() {
    let test_root = TestSysMemory::new();
    sysroot_test_with_args(&test_root, "test_lsmem_raw.expected", &["-r"]);
}

#[test]
fn test_raw_all() {
    let test_root = TestSysMemory::new();
    sysroot_test_with_args(&test_root, "test_lsmem_raw_all.expected", &["-r", "-a"]);
}

#[test]
fn test_raw_bytes() {
    let test_root = TestSysMemory::new();
    sysroot_test_with_args(&test_root, "test_lsmem_raw_bytes.expected", &["-r", "-b"]);
}

#[test]
fn test_raw_noheadings() {
    let test_root = TestSysMemory::new();
    sysroot_test_with_args(
        &test_root,
        "test_lsmem_raw_noheadings.expected",
        &["-r", "-n"],
    );
}

#[test]
fn test_removable_value() {
    // Only "1" means removable; "0" and a missing file mean not removable.
    let test_root = TestSysMemory::new();
    test_root.set_block_attr(0, "removable", None);
    for i in 32..=40 {
        test_root.set_block_attr(i, "removable", Some("0\n"));
    }
    new_ucmd!()
        .arg("-s")
        .arg(test_root.sysroot.path())
        .args(&["-o", "BLOCK,REMOVABLE", "--summary=never"])
        .succeeds()
        .no_stderr()
        .stdout_is(concat!(
            " BLOCK REMOVABLE\n",
            "     0        no\n",
            "   1-6       yes\n",
            " 32-40        no\n",
            "41-149       yes\n",
        ));
}

#[test]
fn test_removable_offline() {
    // REMOVABLE is only shown for online blocks.
    let test_root = TestSysMemory::new();
    for i in 32..=40 {
        test_root.set_block_attr(i, "state", Some("offline\n"));
    }
    let args = ["-o", "BLOCK,REMOVABLE,STATE"];
    new_ucmd!()
        .arg("-s")
        .arg(test_root.sysroot.path())
        .args(&args)
        .arg("--summary=never")
        .succeeds()
        .no_stderr()
        .stdout_is(concat!(
            " BLOCK REMOVABLE   STATE\n",
            "   0-6       yes  online\n",
            " 32-40           offline\n",
            "41-149       yes  online\n",
        ));
    new_ucmd!()
        .arg("-s")
        .arg(test_root.sysroot.path())
        .args(&args)
        .arg("-P")
        .succeeds()
        .no_stderr()
        .stdout_is(concat!(
            "BLOCK=\"0-6\" REMOVABLE=\"yes\" STATE=\"online\"\n",
            "BLOCK=\"32-40\" REMOVABLE=\"\" STATE=\"offline\"\n",
            "BLOCK=\"41-149\" REMOVABLE=\"yes\" STATE=\"online\"\n",
        ));
    new_ucmd!()
        .arg("-s")
        .arg(test_root.sysroot.path())
        .args(&args)
        .arg("-J")
        .succeeds()
        .no_stderr()
        .stdout_contains("\"removable\": false");
}

#[test]
fn test_split_node() {
    let test_root = TestSysMemory::new();
    sysroot_test_with_args(
        &test_root,
        "test_lsmem_split_node.expected",
        &["-S", "node"],
    );
}

#[test]
fn test_split_output_default() {
    // If split is not provided, then it defaults to splitting on the provided(or default) columns
    let test_root = TestSysMemory::new();
    sysroot_test_with_args(
        &test_root,
        "test_lsmem_split_output_default.expected",
        &["-o", "block,size,zones,node"],
    );
}

#[test]
fn test_split_removable() {
    let test_root = TestSysMemory::new();
    sysroot_test_with_args(
        &test_root,
        "test_lsmem_split_removable.expected",
        &["-S", "removable"],
    );
}

#[test]
fn test_split_state() {
    let test_root = TestSysMemory::new();
    sysroot_test_with_args(
        &test_root,
        "test_lsmem_split_state.expected",
        &["-S", "state"],
    );
}

#[test]
fn test_split_none() {
    // "none" (in any case) and non-splittable columns both disable splitting.
    // Vary all splittable attributes across contiguous blocks 0-6.
    let test_root = TestSysMemory::new();
    test_root.set_block_attr(2, "state", Some("offline\n"));
    test_root.set_block_attr(3, "removable", Some("0\n"));
    std::fs::remove_dir_all(test_root.block_dir(4).join("node0")).unwrap();
    write_file_content(&test_root.block_dir(4).join("node1"), ".gitkeep", "");
    for split in ["none", "NONE", "range", "Range,SIZE,block"] {
        new_ucmd!()
            .arg("-s")
            .arg(test_root.sysroot.path())
            .args(&["-S", split, "-o", "RANGE,STATE,BLOCK", "--summary=never"])
            .succeeds()
            .no_stderr()
            .stdout_is(concat!(
                "RANGE                                  STATE  BLOCK\n",
                "0x0000000000000000-0x0000000037ffffff online    0-6\n",
                "0x0000000100000000-0x00000004afffffff online 32-149\n",
            ));
    }
}

#[test]
fn test_split_unknown_column() {
    // util-linux reports the rest of the list starting at the unknown column.
    let test_root = TestSysMemory::new();
    new_ucmd!()
        .arg("-s")
        .arg(test_root.sysroot.path())
        .args(&["-S", "foo,state"])
        .fails()
        .code_is(1)
        .no_stdout()
        .stderr_is("lsmem: unknown column: foo,state\n");
    // "none" is only special on its own.
    new_ucmd!()
        .arg("-s")
        .arg(test_root.sysroot.path())
        .args(&["-S", "state,none"])
        .fails()
        .code_is(1)
        .no_stdout()
        .stderr_is("lsmem: unknown column: none\n");
    // Empty list items are rejected as unknown columns.
    new_ucmd!()
        .arg("-s")
        .arg(test_root.sysroot.path())
        .args(&["-S", "state,,node"])
        .fails()
        .code_is(1)
        .no_stdout()
        .stderr_is("lsmem: unknown column: ,node\n");
}

#[test]
fn test_split_leading_plus() {
    let test_root = TestSysMemory::new();
    test_root.set_block_attr(2, "state", Some("offline\n"));
    test_root.set_block_attr(3, "removable", Some("0\n"));
    new_ucmd!()
        .arg("-s")
        .arg(test_root.sysroot.path())
        .args(&["-S", "+state", "-o", "BLOCK,STATE", "-r"])
        .succeeds()
        .no_stderr()
        .stdout_is(concat!(
            "BLOCK STATE\n",
            "0-1 online\n",
            "2 offline\n",
            "3-6 online\n",
            "32-149 online\n",
        ));
}

#[test]
fn test_split_zones() {
    let test_root = TestSysMemory::new();
    sysroot_test_with_args(
        &test_root,
        "test_lsmem_split_zones.expected",
        &["-S", "zones"],
    );
}

#[test]
fn test_state_going_offline() {
    // util-linux prints "on->off" rather than the kernel's "going-offline".
    let test_root = TestSysMemory::new();
    test_root.set_block_attr(40, "state", Some("going-offline\n"));
    new_ucmd!()
        .arg("-s")
        .arg(test_root.sysroot.path())
        .args(&["-o", "BLOCK,STATE", "--summary=never"])
        .succeeds()
        .no_stderr()
        .stdout_is(concat!(
            " BLOCK   STATE\n",
            "   0-6  online\n",
            " 32-39  online\n",
            "    40 on->off\n",
            "41-149  online\n",
        ));
    new_ucmd!()
        .arg("-s")
        .arg(test_root.sysroot.path())
        .args(&["-o", "BLOCK,STATE", "-P"])
        .succeeds()
        .no_stderr()
        .stdout_contains("BLOCK=\"40\" STATE=\"on->off\"\n");
}

#[test]
fn test_state_unrecognized() {
    // A missing, empty, or unrecognized state file means unknown state ("?").
    let test_root = TestSysMemory::new();
    test_root.set_block_attr(32, "state", None);
    test_root.set_block_attr(33, "state", Some("bogus\n"));
    test_root.set_block_attr(34, "state", Some(""));
    test_root.set_block_attr(35, "state", Some("unknown\n"));
    new_ucmd!()
        .arg("-s")
        .arg(test_root.sysroot.path())
        .args(&["-o", "BLOCK,STATE", "--summary=never"])
        .succeeds()
        .no_stderr()
        .stdout_is(concat!(
            " BLOCK  STATE\n",
            "   0-6 online\n",
            " 32-35      ?\n",
            "36-149 online\n",
        ));
}

#[test]
fn test_zones_unusual_valid_zones() {
    // Missing or empty valid_zones means no zones, repeated spaces are skipped,
    // and unrecognized zones show as "Unknown" without merging adjacent blocks.
    let test_root = TestSysMemory::new();
    test_root.set_block_attr(35, "valid_zones", None);
    test_root.set_block_attr(36, "valid_zones", Some(""));
    test_root.set_block_attr(37, "valid_zones", Some("Normal  Movable\n"));
    test_root.set_block_attr(38, "valid_zones", Some("Normal Bogus\n"));
    test_root.set_block_attr(39, "valid_zones", Some("Normal Bogus\n"));
    new_ucmd!()
        .arg("-s")
        .arg(test_root.sysroot.path())
        .args(&["-o", "BLOCK,ZONES,STATE", "--summary=never"])
        .succeeds()
        .no_stderr()
        .stdout_is(concat!(
            " BLOCK          ZONES  STATE\n",
            "     0           None online\n",
            "   1-6          DMA32 online\n",
            " 32-34         Normal online\n",
            " 35-36                online\n",
            "    37 Normal/Movable online\n",
            "    38 Normal/Unknown online\n",
            "    39 Normal/Unknown online\n",
            "40-149         Normal online\n",
        ));
}

#[test]
fn test_summary_always() {
    let test_root = TestSysMemory::new();
    sysroot_test_with_args(
        &test_root,
        "test_lsmem_summary_always.expected",
        &["--summary=always"],
    );
}

#[test]
fn test_summary_empty() {
    let test_root = TestSysMemory::new();
    sysroot_test_with_args(
        &test_root,
        "test_lsmem_summary_empty.expected",
        &["--summary"],
    );
}

#[test]
fn test_summary_never() {
    let test_root = TestSysMemory::new();
    sysroot_test_with_args(
        &test_root,
        "test_lsmem_summary_never.expected",
        &["--summary=never"],
    );
}

#[test]
fn test_summary_only() {
    let test_root = TestSysMemory::new();
    sysroot_test_with_args(
        &test_root,
        "test_lsmem_summary_only.expected",
        &["--summary=only"],
    );
}

#[test]
fn test_summary_conflict_json() {
    new_ucmd!().arg("--summary").arg("-J").fails().code_is(1);
}

#[test]
fn test_summary_conflict_pairs() {
    new_ucmd!().arg("--summary").arg("-P").fails().code_is(1);
}

#[test]
fn test_summary_conflict_raw() {
    new_ucmd!().arg("--summary").arg("-r").fails().code_is(1);
}

#[test]
fn test_table() {
    let test_root = TestSysMemory::new();
    sysroot_test_with_args(&test_root, "test_lsmem_table.expected", &[]);
}

#[test]
fn test_table_all() {
    let test_root = TestSysMemory::new();
    sysroot_test_with_args(&test_root, "test_lsmem_table_all.expected", &["-a"]);
}

#[test]
fn test_table_bytes() {
    let test_root = TestSysMemory::new();
    sysroot_test_with_args(&test_root, "test_lsmem_table_bytes.expected", &["-b"]);
}

#[test]
fn test_table_last_column_not_padded() {
    let test_root = TestSysMemory::new();
    for i in 32..=40 {
        test_root.set_block_attr(i, "state", Some("offline\n"));
    }
    // A left-aligned last column is not padded on the right.
    new_ucmd!()
        .arg("-s")
        .arg(test_root.sysroot.path())
        .args(&["-o", "STATE,RANGE", "--summary=never"])
        .succeeds()
        .no_stderr()
        .stdout_is(concat!(
            "  STATE RANGE\n",
            " online 0x0000000000000000-0x0000000037ffffff\n",
            "offline 0x0000000100000000-0x0000000147ffffff\n",
            " online 0x0000000148000000-0x00000004afffffff\n",
        ));
    // An empty right-aligned last cell is not padded either; only the separator remains.
    new_ucmd!()
        .arg("-s")
        .arg(test_root.sysroot.path())
        .args(&["-o", "BLOCK,STATE,REMOVABLE", "--summary=never"])
        .succeeds()
        .no_stderr()
        .stdout_is(concat!(
            " BLOCK   STATE REMOVABLE\n",
            "   0-6  online       yes\n",
            " 32-40 offline \n",
            "41-149  online       yes\n",
        ));
}

#[test]
fn test_table_noheadings_column_widths() {
    // Without headers, columns are only as wide as their data (except SIZE,
    // which keeps a minimum width of 5). Empty columns have width 0.
    let test_root = TestSysMemory::new();
    for i in 32..=40 {
        test_root.set_block_attr(i, "state", Some("offline\n"));
    }
    new_ucmd!()
        .arg("-s")
        .arg(test_root.sysroot.path())
        .args(&["-n", "-o", "BLOCK,REMOVABLE,STATE", "--summary=never"])
        .succeeds()
        .no_stderr()
        .stdout_is(concat!(
            "   0-6 yes  online\n",
            " 32-40     offline\n",
            "41-149 yes  online\n",
        ));

    // SIZE keeps a minimum width of 5 with --noheadings even for 4-char values.
    new_ucmd!()
        .arg("-s")
        .arg(test_root.sysroot.path())
        .args(&["-n", "-a", "-o", "BLOCK,SIZE", "--summary=never"])
        .succeeds()
        .no_stderr()
        .stdout_contains("  0  128M\n");

    let test_root = TestSysMemory::new();
    for i in MEMORY_BLOCK_IDS {
        std::fs::remove_dir_all(test_root.block_dir(i).join("node0")).unwrap();
    }
    new_ucmd!()
        .arg("-s")
        .arg(test_root.sysroot.path())
        .args(&["-n", "-o", "NODE,BLOCK", "--summary=never"])
        .succeeds()
        .no_stderr()
        .stdout_is("    0-6\n 32-149\n");
}

#[test]
fn test_table_noheadings() {
    let test_root = TestSysMemory::new();
    sysroot_test_with_args(&test_root, "test_lsmem_table_noheadings.expected", &["-n"]);
}
