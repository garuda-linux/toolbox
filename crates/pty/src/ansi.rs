//! ANSI escape sequences in program output, removed for logs and plain
//! reports.

#[cfg(test)]
mod tests;

use core::str::Chars;

pub const ESCAPE: char = '\u{1b}';

/// Whether `character` is text a view may show or a program may receive
/// as typed: anything but a control character, except the tab and the
/// line breaks.
pub fn is_plain_text_char(character: char) -> bool {
    !character.is_control() || matches!(character, '\t' | '\n' | '\r')
}

/// Remove ANSI escape sequences (colours, cursor movement, titles) from
/// `text`. An unfinished sequence at the end is dropped too.
///
/// Other control characters go as well, except the tab and the line
/// breaks: the result is copied and uploaded as plain text, and a stray
/// one would still drive the terminal that shows it.
#[must_use = "the stripped text is returned, the input is unchanged"]
pub fn strip_ansi(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();

    while let Some(ch) = chars.next() {
        if ch == ESCAPE {
            read_escape(&mut chars);
            continue;
        }

        if is_plain_text_char(ch) {
            out.push(ch);
        }
    }

    out
}

/// Read the rest of an escape sequence after ESC and return it.
pub fn read_escape<'text>(chars: &mut Chars<'text>) -> &'text str {
    let start = chars.as_str();

    skip_escape(chars);
    start
        .get(..start.len() - chars.as_str().len())
        .unwrap_or_default()
}

fn skip_escape(chars: &mut Chars<'_>) {
    let Some(kind) = chars.next() else {
        return;
    };

    match kind {
        '[' => {
            for next in chars.by_ref() {
                if ('@'..='~').contains(&next) {
                    return;
                }
            }
        }
        // OSC (window titles, hyperlinks) ends with BEL or ESC \. The
        // other strings (DCS, SOS, PM, APC) end with ESC \ alone.
        ']' | 'P' | 'X' | '^' | '_' => {
            while let Some(next) = chars.next() {
                if next == '\u{7}' && kind == ']' {
                    return;
                }

                if next == ESCAPE && chars.as_str().starts_with('\\') {
                    chars.next();
                    return;
                }
            }
        }
        // tput sgr0 selects a character set this way:
        // intermediate bytes, then one final byte.
        ' '..='/' => {
            for next in chars.by_ref() {
                if !(' '..='/').contains(&next) {
                    return;
                }
            }
        }
        _ => {}
    }
}

/// One line of a program's output as a terminal leaves it, without its
/// line break: escape sequences and control characters gone, and of the
/// redraws each `\r` starts only the last, as a progress bar ends.
#[must_use = "the line is returned, the input is unchanged"]
pub fn final_line(line: &str) -> String {
    let stripped = strip_ansi(line);
    let ended = stripped.trim_end_matches(['\r', '\n']);
    ended.rsplit('\r').next().unwrap_or_default().to_owned()
}
