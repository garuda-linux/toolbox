use core::ops::Range;

use crate::{Screen, Terminal, TerminalSize};

pub fn fed(columns: u16, rows: u16, bytes: &[u8]) -> Terminal {
    let mut terminal = Terminal::new(TerminalSize { columns, rows });
    terminal.feed(bytes);
    terminal
}

pub fn texts(terminal: &Terminal) -> Vec<String> {
    row_texts(&terminal.view())
}

/// One text per row, each without its trailing blanks.
pub fn row_texts(screen: &Screen) -> Vec<String> {
    let mut text = String::new();
    screen.write_text(&mut text);
    text.split('\n').map(str::to_owned).collect()
}

pub fn numbered_lines(numbers: Range<usize>) -> Vec<u8> {
    numbers
        .flat_map(|number| format!("line{number}\r\n").into_bytes())
        .collect()
}
