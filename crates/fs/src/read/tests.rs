use std::fs;

use super::{absent_as_none, read_capped, read_capped_secret, read_whole};

/// Fails the way a disk does, after the bytes before it.
struct Broken;

impl std::io::Read for Broken {
    fn read(&mut self, _buf: &mut [u8]) -> std::io::Result<usize> {
        Err(std::io::Error::other("the disk went away"))
    }
}

/// Hands out one byte a call, which makes a growing buffer grow many times.
struct Trickle<'bytes>(&'bytes [u8]);

impl std::io::Read for Trickle<'_> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let (Some((first, rest)), Some(slot)) = (self.0.split_first(), buf.first_mut()) else {
            return Ok(0);
        };

        *slot = *first;
        self.0 = rest;
        Ok(1)
    }
}

#[test]
fn a_capped_read_takes_up_to_the_limit_and_refuses_more() {
    assert_eq!(
        read_capped::<Vec<u8>>(&b"four"[..], 4).unwrap(),
        Some(b"four".to_vec())
    );
    assert_eq!(
        read_capped::<Vec<u8>>(&b""[..], 4).unwrap(),
        Some(Vec::new())
    );
    assert_eq!(read_capped::<Vec<u8>>(&b"fives"[..], 4).unwrap(), None);
}

#[test]
fn a_capped_read_reads_one_byte_past_the_limit_and_no_more() {
    let mut source = &b"0123456789"[..];

    assert_eq!(read_capped::<Vec<u8>>(&mut source, 4).unwrap(), None);
    assert_eq!(source, b"56789");
}

#[test]
fn a_capped_read_that_fails_midway_is_an_error() {
    let source = std::io::Read::chain(&b"root:$6$hash"[..], Broken);

    read_capped::<Vec<u8>>(source, 64).unwrap_err();
}

#[test]
fn a_secret_read_keeps_the_buffer_it_reserved_up_front() {
    let secret = [b'x'; 300];

    let read = read_capped_secret::<Vec<u8>>(Trickle(&secret), 300)
        .unwrap()
        .unwrap();

    assert_eq!(read, secret);
    assert_eq!(read.capacity(), 301);
}

#[test]
fn a_secret_read_refuses_more_than_the_limit() {
    assert_eq!(
        read_capped_secret::<Vec<u8>>(Trickle(b"fives"), 4).unwrap(),
        None
    );
}

#[test]
fn a_whole_file_past_the_limit_is_too_large() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("file");
    fs::write(&path, "fives").unwrap();

    assert_eq!(read_whole(&path, 5).unwrap(), b"fives");
    assert_eq!(
        read_whole(&path, 4).unwrap_err().kind(),
        std::io::ErrorKind::FileTooLarge
    );
}

#[test]
fn only_a_missing_file_reads_as_none() {
    let dir = tempfile::tempdir().unwrap();

    assert_eq!(
        absent_as_none(read_whole(&dir.path().join("gone"), 4)).unwrap(),
        None
    );
    absent_as_none(read_whole(dir.path(), 4)).unwrap_err();
}
