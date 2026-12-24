use core::time::Duration;
use std::ffi::OsStr;
use std::io::Write;
use std::sync::Arc;
use std::time::Instant;

use toolbox_cli::output::Glyphs;

use super::{CLEAR, Spinner, drawn, frame, wanted};

#[derive(Clone, Default)]
struct Shared(Arc<parking_lot::Mutex<Vec<u8>>>);

impl Shared {
    fn text(&self) -> String {
        String::from_utf8(self.0.lock().clone()).unwrap()
    }
}

impl Write for Shared {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.lock().extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[test]
fn the_frames_go_round() {
    assert_eq!(frame(0, Glyphs::Unicode), '⠋');
    assert_eq!(frame(1, Glyphs::Unicode), '⠙');
    assert_eq!(frame(9, Glyphs::Unicode), '⠏');
    assert_eq!(frame(10, Glyphs::Unicode), '⠋');
}

#[test]
fn a_frame_redraws_its_line_from_the_start() {
    assert_eq!(
        drawn(2, "Reading the system…", Glyphs::Unicode, None),
        "\r⠹ Reading the system…"
    );
}

#[test]
fn ascii_glyphs_spin_a_bar_and_end_in_three_dots() {
    assert_eq!(
        drawn(1, "Reading the system…", Glyphs::Ascii, None),
        "\r/ Reading the system..."
    );
    assert_eq!(frame(4, Glyphs::Ascii), '|');
}

#[test]
fn it_spins_only_on_a_terminal() {
    assert!(wanted(true, None));
    assert!(!wanted(false, None));
}

#[test]
fn a_dumb_terminal_gets_no_spinner() {
    assert!(!wanted(true, Some(OsStr::new("dumb"))));
}

#[test]
fn a_read_done_before_the_first_frame_leaves_nothing() {
    let err = Shared::default();
    let spinner = Spinner::on(
        err.clone(),
        "Reading",
        Glyphs::Unicode,
        Duration::from_secs(60),
        None,
    );

    drop(spinner);

    assert_eq!(err.text(), "");
}

#[test]
fn a_drawn_spinner_is_cleared_when_it_goes() {
    let err = Shared::default();
    let spinner = Spinner::on(
        err.clone(),
        "Reading",
        Glyphs::Unicode,
        Duration::ZERO,
        None,
    );

    let deadline = Instant::now() + Duration::from_secs(5);
    while err.text().is_empty() && Instant::now() < deadline {
        std::thread::yield_now();
    }

    drop(spinner);

    let text = err.text();
    assert!(text.starts_with("\r⠋ Reading"), "{text:?}");
    assert!(text.ends_with(CLEAR), "{text:?}");
}

#[test]
fn frames_on_a_narrow_terminal_stay_on_one_line() {
    let mut terminal = toolbox_terminal::Terminal::new(toolbox_terminal::TerminalSize {
        columns: 10,
        rows: 6,
    });

    for tick in 0..3 {
        terminal.feed_str(&drawn(
            tick,
            "Reading the system…",
            Glyphs::Unicode,
            Some(10),
        ));
    }

    terminal.feed_str(CLEAR);

    assert_eq!(terminal.to_plain_text().trim(), "");
}
