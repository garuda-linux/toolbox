//! A program's output split into characters and escape sequences, also
//! when a sequence is split over two pieces of output.

/// A sequence longer than this is no sequence a terminal knows. It passes
/// as it is, so a broken one cannot hold back the output for good.
const LONGEST: usize = 256;

#[derive(Debug, PartialEq, Eq)]
pub enum Token {
    Char(char),
    /// `ESC [ params last`, a control sequence.
    Csi {
        raw: String,
        params: String,
        last: char,
    },
    /// Any other sequence, which moves no cursor.
    Other(String),
}

#[derive(Debug, Default)]
enum State {
    #[default]
    Ground,
    Escape,
    Csi,
    /// An operating system command or another string up to `BEL` or `ST`.
    Text,
    TextEscape,
}

#[derive(Debug, Default)]
pub struct Parser {
    state: State,
    sequence: String,
}

impl Parser {
    /// The token `character` ends, `None` inside a sequence.
    pub fn push(&mut self, character: char) -> Option<Token> {
        if matches!(self.state, State::Ground) {
            if character != '\u{1b}' {
                return Some(Token::Char(character));
            }

            self.state = State::Escape;
        }

        self.sequence.push(character);
        let ended = match self.state {
            State::Ground => false,
            State::Escape => self.escape(character),
            State::Csi => ('\u{40}'..='\u{7e}').contains(&character),
            State::Text => {
                if character == '\u{1b}' {
                    self.state = State::TextEscape;
                }

                character == '\u{7}'
            }
            State::TextEscape => true,
        };

        if ended {
            return Some(self.token());
        }

        (self.sequence.len() > LONGEST).then(|| self.token())
    }

    const fn escape(&mut self, character: char) -> bool {
        match character {
            '\u{1b}' if self.sequence.len() == 1 => false,
            '[' => {
                self.state = State::Csi;
                false
            }
            ']' | 'P' | '_' | '^' | 'X' => {
                self.state = State::Text;
                false
            }
            '\u{20}'..='\u{2f}' => false,
            _ => true,
        }
    }

    fn token(&mut self) -> Token {
        let raw = core::mem::take(&mut self.sequence);
        let csi = matches!(self.state, State::Csi);
        self.state = State::Ground;

        match raw.chars().last() {
            Some(last) if csi && ('\u{40}'..='\u{7e}').contains(&last) => Token::Csi {
                params: raw
                    .get(2..raw.len() - last.len_utf8())
                    .unwrap_or_default()
                    .to_owned(),
                raw,
                last,
            },
            _ => Token::Other(raw),
        }
    }
}
