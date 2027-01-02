// This file is part of the uutils util-linux package.
//
// For the full copyright and license information, please view the LICENSE
// file that was distributed with this source code.

#[cfg(target_os = "linux")]
use uutests::new_ucmd;

#[test]
#[cfg(target_os = "linux")]
fn test_default_shows_the_limits() {
    let res = new_ucmd!().succeeds();
    let stdout = res.no_stderr().stdout_str();
    let header: Vec<_> = stdout.lines().next().unwrap().split_whitespace().collect();
    assert_eq!(header, ["RESOURCE", "DESCRIPTION", "LIMIT", "USED", "USE%"]);
}

#[test]
#[cfg(target_os = "linux")]
fn test_output_columns_without_resource() {
    let res = new_ucmd!().args(&["-o", "RESOURCE,LIMIT"]).succeeds();
    let stdout = res.no_stderr().stdout_str();
    let header: Vec<_> = stdout.lines().next().unwrap().split_whitespace().collect();
    assert_eq!(header, ["RESOURCE", "LIMIT"]);
}

#[test]
#[cfg(target_os = "linux")]
fn test_semaphore_limits_description() {
    new_ucmd!()
        .args(&["-s", "-g"])
        .succeeds()
        .no_stderr()
        .stdout_contains("Max semaphores per semaphore set.");
}

#[test]
#[cfg(target_os = "linux")]
fn test_unknown_id() {
    new_ucmd!()
        .args(&["-m", "-i", "2147483647"])
        .succeeds()
        .no_stdout()
        .stderr_is("lsipc: id 2147483647 not found\n");
}

#[test]
#[cfg(target_os = "linux")]
fn test_pretty_titles_follow_the_columns() {
    let id = unsafe { libc::shmget(libc::IPC_PRIVATE, 4096, libc::IPC_CREAT | 0o600) };
    if id < 0 {
        return;
    }
    struct Segment(i32);
    impl Drop for Segment {
        fn drop(&mut self) {
            unsafe {
                libc::shmctl(self.0, libc::IPC_RMID, std::ptr::null_mut());
            }
        }
    }
    let _segment = Segment(id);
    let id_text = id.to_string();
    let res = new_ucmd!().args(&["-m", "-i", &id_text]).succeeds();
    let stdout = res.no_stderr().stdout_str().to_owned();
    assert!(stdout.contains("Segment size:"), "{stdout}");
    // an empty value still gets its title
    assert!(stdout.contains("Status:"), "{stdout}");
    assert!(!stdout.contains("Messages:"), "{stdout}");
}
