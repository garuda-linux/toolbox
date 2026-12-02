use std::io::{BufRead as _, Read as _};

use super::WipingReader;

const SECRET: &str = "correct horse battery staple";

fn holds(buffer: &[u8], text: &str) -> bool {
    buffer
        .windows(text.len())
        .any(|window| window == text.as_bytes())
}

#[test]
fn read_lines_leave_nothing_in_the_buffer_and_the_rest_stays_readable() {
    let input = format!("{{\"version\":1}}\nsecret 2 {SECRET}\n{{\"type\":\"cancel\"}}\n");
    let mut reader = WipingReader::new(input.as_bytes());
    let mut line = Vec::new();

    reader.read_until(b'\n', &mut line).unwrap();
    reader.read_until(b'\n', &mut line).unwrap();

    assert!(!holds(reader.held(), SECRET));
    assert!(!holds(reader.held(), "version"));

    let mut rest = String::new();
    reader.read_to_string(&mut rest).unwrap();
    assert_eq!(rest, "{\"type\":\"cancel\"}\n");
}

#[test]
fn a_read_in_small_pieces_wipes_what_it_took() {
    let mut reader = WipingReader::new(SECRET.as_bytes());
    let mut piece = [0_u8; 7];
    let mut read: Vec<u8> = Vec::new();

    while let Ok(count @ 1..) = reader.read(&mut piece) {
        read.extend(piece.iter().take(count).copied());
    }

    assert_eq!(read, SECRET.as_bytes());
    assert!(reader.held().iter().all(|byte| *byte == 0));
}
