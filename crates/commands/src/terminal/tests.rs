use core::time::Duration;
use std::fs::File;
use std::io::Write as _;
use std::os::fd::{AsFd as _, OwnedFd};
use std::sync::mpsc;

use toolbox_cli::confirm::{Interrupted, NoLine, Signal};

use super::{
    Ahead, LINE_BYTES, Typed, Waiting, answered, read_answer, read_line_from, read_secret,
    secret_answer, typed_ahead,
};

/// Interrupted once by a signal, then the line.
struct Signalled<'bytes> {
    signalled: bool,
    rest: &'bytes [u8],
}

impl std::io::Read for Signalled<'_> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if !self.signalled {
            self.signalled = true;
            return Err(std::io::ErrorKind::Interrupted.into());
        }

        self.rest.read(buf)
    }
}

fn typed(bytes: &[u8]) -> Typed {
    read_secret(&mut &*bytes)
}

#[test]
fn a_line_ends_with_return_or_a_line_feed() {
    assert_eq!(typed(b"hunter2\r"), Typed::Line("hunter2".to_owned()));
    assert_eq!(
        typed(b"hunter2\nignored"),
        Typed::Line("hunter2".to_owned())
    );
}

#[test]
fn backspace_takes_back_the_last_character() {
    assert_eq!(typed(b"ab\x7fc\r"), Typed::Line("ac".to_owned()));
    assert_eq!(
        typed("pä\x08ss\r".as_bytes()),
        Typed::Line("pss".to_owned())
    );
}

/// One byte more than a password may hold, so the password check refuses
/// a longer secret as the stdin path does.
#[test]
fn a_secret_keeps_one_byte_past_the_password_room() {
    let long = format!("{}\r", "a".repeat(LINE_BYTES + 5));

    assert_eq!(typed(long.as_bytes()), Typed::Line("a".repeat(LINE_BYTES)));
}

#[test]
fn a_secret_of_the_longest_line_takes_its_line_break_in_place() {
    let longest = format!("{}\r", "a".repeat(LINE_BYTES));
    let Typed::Line(mut line) = typed(longest.as_bytes()) else {
        panic!("no line was read");
    };

    let (at, room) = (line.as_ptr(), line.capacity());

    line.push('\n');

    assert_eq!((line.as_ptr(), line.capacity()), (at, room));
}

#[test]
fn control_c_cancels_and_control_d_on_an_empty_line_closes() {
    assert_eq!(typed(b"secr\x03et\r"), Typed::Cancelled);
    assert_eq!(typed(b"\x04"), Typed::Closed);
    assert_eq!(typed(b""), Typed::Closed);
}

#[test]
fn input_that_ends_without_return_is_closed_not_taken() {
    assert_eq!(typed(b"half"), Typed::Closed);
}

fn piped(bytes: &[u8]) -> std::io::PipeReader {
    let (reader, mut writer) = std::io::pipe().unwrap();

    writer.write_all(bytes).unwrap();
    drop(writer);
    reader
}

/// Nothing past the line is read, so the next reader still gets it.
#[test]
fn the_first_stdin_line_leaves_the_rest_of_the_input_unread() {
    let reader = piped(b"one\ntwo\n");

    assert_eq!(read_line_from(reader.as_fd()), Ok("one".to_owned()));
    assert_eq!(read_line_from(reader.as_fd()), Ok("two".to_owned()));
    assert_eq!(read_line_from(reader.as_fd()), Err(NoLine::Missing));
}

#[test]
fn a_stdin_line_of_the_password_room_is_taken_and_a_longer_one_refused() {
    let fits = format!("{}\n", "a".repeat(LINE_BYTES));
    let too_long = format!("{}\n", "a".repeat(LINE_BYTES + 1));

    assert_eq!(
        read_line_from(piped(fits.as_bytes()).as_fd()),
        Ok("a".repeat(LINE_BYTES))
    );
    assert_eq!(
        read_line_from(piped(too_long.as_bytes()).as_fd()),
        Err(NoLine::TooLong)
    );
}

#[test]
fn a_stdin_line_without_its_line_end_is_taken_at_the_end_of_input() {
    assert_eq!(
        read_line_from(piped(b"half").as_fd()),
        Ok("half".to_owned())
    );
    assert_eq!(read_line_from(piped(b"").as_fd()), Err(NoLine::Missing));
}

#[test]
fn a_signal_during_the_secret_is_read_past() {
    let mut input = Signalled {
        signalled: false,
        rest: b"hunter2\r",
    };

    assert_eq!(read_secret(&mut input), Typed::Line("hunter2".to_owned()));
}

#[test]
fn input_is_hung_up_once_its_other_end_closed() {
    let (reader, mut writer) = std::io::pipe().unwrap();

    assert_eq!(typed_ahead(reader.as_fd(), Duration::ZERO), Ahead::Nothing);
    writer.write_all(b"y\n").unwrap();
    assert_eq!(typed_ahead(reader.as_fd(), Duration::ZERO), Ahead::Typed);
    drop(writer);
    assert_eq!(
        typed_ahead(piped(b"").as_fd(), Duration::ZERO),
        Ahead::HungUp
    );
}

#[test]
fn a_hung_up_input_ends_the_wait_for_a_secret() {
    let tty = File::from(OwnedFd::from(piped(b"")));
    let (sent, got) = mpsc::channel();

    std::thread::Builder::new()
        .name("hung-up".to_owned())
        .spawn(move || {
            let mut waiting = Waiting {
                tty: &tty,
                wanted: &|| true,
            };

            sent.send(read_secret(&mut waiting)).ok();
        })
        .unwrap();

    assert_eq!(got.recv_timeout(Duration::from_secs(5)), Ok(Typed::Closed));
}

#[test]
fn the_question_waits_for_a_line_until_a_signal_comes() {
    let (reader, mut writer) = std::io::pipe().unwrap();

    assert!(!answered(reader.as_fd(), &|| Some(Signal::Terminate)));

    writer.write_all(b"y\n").unwrap();
    assert!(answered(reader.as_fd(), &|| None));
}

#[test]
fn a_signal_at_the_secret_names_its_exit_and_drops_what_was_typed() {
    let line = || Typed::Line("hunter2".to_owned());

    assert_eq!(
        secret_answer(line(), Some(Signal::Terminate)),
        Err(Interrupted(Signal::Terminate))
    );
    assert_eq!(
        secret_answer(Typed::Closed, Some(Signal::HangUp)),
        Err(Interrupted(Signal::HangUp))
    );
    assert_eq!(
        secret_answer(Typed::Cancelled, None),
        Err(Interrupted(Signal::Interrupt))
    );
    assert_eq!(secret_answer(line(), None), Ok(Some("hunter2".to_owned())));
    assert_eq!(secret_answer(Typed::Closed, None), Ok(None));
}

/// Ctrl+D at `Continue? [y/N]` ends the input where the terminal echoes no
/// line break, so the shell's prompt would follow on the question's line.
#[test]
fn an_answer_cut_off_by_the_end_of_input_ends_its_line() {
    let echoed = |typed: &[u8]| {
        let mut echo = Vec::new();
        let answer = read_answer(typed, &mut echo);
        (answer, echo)
    };

    assert_eq!(echoed(b""), (None, b"\n".to_vec()));
    assert_eq!(echoed(b"n"), (Some("n".to_owned()), b"\n".to_vec()));
    assert_eq!(echoed(b"n\n"), (Some("n\n".to_owned()), Vec::new()));
}
