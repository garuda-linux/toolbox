use std::io::{self, Write};

use toolbox_cli::Exit;

use super::{finished, lost_hint};
use crate::out::{Out, OutputSettings};

struct Failing(io::ErrorKind);

impl Write for Failing {
    fn write(&mut self, _bytes: &[u8]) -> io::Result<usize> {
        Err(io::Error::from(self.0))
    }

    fn flush(&mut self) -> io::Result<()> {
        Err(io::Error::from(io::ErrorKind::Other))
    }
}

fn written(writer: &mut dyn Write, exit: Exit) -> Result<Exit, io::ErrorKind> {
    let mut out = Out::new(writer, OutputSettings::default());
    write!(out, "rows");
    write!(out, "more rows");
    finished(exit, out.finish().failed)
}

#[test]
fn output_that_reached_its_reader_keeps_the_exit_code() {
    assert_eq!(
        written(&mut Vec::new(), Exit::Attention),
        Ok(Exit::Attention)
    );
}

#[test]
fn output_that_failed_ends_as_a_failure_of_the_first_error() {
    assert_eq!(
        written(&mut Failing(io::ErrorKind::StorageFull), Exit::Success),
        Err(io::ErrorKind::StorageFull)
    );
}

#[test]
fn a_reader_that_stopped_reading_ends_the_command_quietly() {
    assert_eq!(
        written(&mut Failing(io::ErrorKind::BrokenPipe), Exit::Success),
        Ok(Exit::Success)
    );
}

#[test]
fn a_hangup_keeps_its_code_when_the_terminal_is_gone() {
    assert_eq!(
        written(&mut Failing(io::ErrorKind::Other), Exit::HungUp),
        Ok(Exit::HungUp)
    );
}

#[test]
fn a_change_that_worked_says_so_when_its_output_was_lost() {
    assert!(lost_hint(Exit::Success, true).is_some_and(|hint| hint.contains("ended well")));
    assert_eq!(lost_hint(Exit::Failure, true), None);
    assert_eq!(lost_hint(Exit::Success, false), None);
}
