use std::io::{self, Read};

use zeroize::Zeroizing;

use super::super::{KindReadError, capped};

/// Fails the way a disk does, after the bytes before it.
struct Broken;

impl Read for Broken {
    fn read(&mut self, _buf: &mut [u8]) -> io::Result<usize> {
        Err(io::Error::other("the disk went away"))
    }
}

/// The bytes read before the failure stay in the self-wiping buffer, which
/// the failure drops, so none of them is handed on.
#[test]
fn a_read_that_fails_midway_hands_on_none_of_the_bytes_it_read() {
    let source = (&b"root:$6$hash"[..]).chain(Broken);

    assert!(matches!(
        capped::<Zeroizing<Vec<u8>>>(source),
        Err(KindReadError::Io(_))
    ));
}

#[test]
fn a_file_past_the_limit_is_refused_after_one_byte_more() {
    let source = io::repeat(b'x').take(u64::try_from(super::super::MAX_FILE_BYTES).unwrap() + 1);

    assert!(matches!(
        capped::<Zeroizing<Vec<u8>>>(source),
        Err(KindReadError::TooLarge)
    ));
}
