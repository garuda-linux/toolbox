use super::{read, read_optional};
use crate::ProbeError;

const PASSWD: &str = toolbox_plan::testing::accounts::PASSWD;

/// The Lima VM's `passwd` with a Latin-1 byte as root's full name.
#[test]
fn a_byte_that_is_no_utf8_does_not_fail_the_read() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("passwd");

    let (root, rest) = PASSWD.split_once("::/root").unwrap();

    std::fs::write(
        &path,
        [root.as_bytes(), b":\xFF:/root", rest.as_bytes()].concat(),
    )
    .unwrap();

    let text = read(&path).unwrap();

    assert_eq!(text.lines().count(), PASSWD.lines().count());
    assert!(
        text.starts_with("root:x:0:0:\u{fffd}:/root:/usr/bin/bash"),
        "{text}"
    );
    assert_eq!(read_optional(&path).unwrap(), Some(text));
}

#[test]
fn a_missing_file_fails_unless_it_is_optional() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("absent");

    assert_eq!(read(&path), Err(ProbeError::Unavailable));
    assert_eq!(read_optional(&path).unwrap(), None);
}

/// A disk that failed can leave a file of zeros, with or without other bytes.
#[test]
fn a_file_with_nul_bytes_is_no_text() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("passwd");
    let half = PASSWD.len() / 2;
    let zeros = vec![0; PASSWD.len()];

    for bytes in [
        zeros.clone(),
        [&PASSWD.as_bytes()[..half], &zeros[half..]].concat(),
    ] {
        std::fs::write(&path, bytes).unwrap();

        assert!(read(&path).unwrap_err().is_failure());
        assert!(read_optional(&path).unwrap_err().is_failure());
    }
}

#[test]
fn a_named_pipe_is_refused_and_a_masked_file_is_empty() {
    let dir = tempfile::tempdir().unwrap();
    let pipe = dir.path().join("pipe");
    let masked = dir.path().join("masked");
    rustix::fs::mkfifoat(rustix::fs::CWD, &pipe, rustix::fs::Mode::RUSR).unwrap();
    std::os::unix::fs::symlink("/dev/null", &masked).unwrap();

    assert!(read(&pipe).unwrap_err().is_failure());
    assert_eq!(read(&masked).unwrap(), "");
}
