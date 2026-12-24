//! Text, variables and plurals as ICU `MessageFormat`, the part Transifex
//! reads in Structured JSON. Apostrophes follow ICU's optional doubling: a
//! quote starts quoting only before a brace, a quote, or `#` in a plural.

#[cfg(test)]
mod tests;

use crate::translations::model::{Part, Plural};

/// What an ICU message holds that Fluent here cannot, or a brace that does
/// not pair.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum IcuError {
    #[error("has an unbalanced closing brace")]
    UnbalancedBrace,
    #[error("has a brace that is never closed")]
    OpenBrace,
    #[error("has an ICU select, which Fluent here cannot hold")]
    Select,
    #[error("has an ICU `{0}` argument (plain, number)")]
    Argument(String),
    #[error("has an exact plural key such as =1")]
    ExactKey,
    #[error("has a plural offset")]
    Offset,
    #[error("has a plural key `{0}` without a branch")]
    NoBranch(String),
    #[error("has a plural without `other`")]
    NoOther,
}

struct Reader {
    chars: Vec<char>,
    at: usize,
}

impl Reader {
    fn peek(&self) -> Option<char> {
        self.chars.get(self.at).copied()
    }

    /// Reads until the end, or until the `}` closing a plural branch,
    /// which it leaves for the caller. `plural` is the plural's variable.
    fn message(&mut self, plural: Option<&str>) -> Result<Vec<Part>, IcuError> {
        let mut parts: Vec<Part> = Vec::new();
        let mut text = String::new();

        while let Some(character) = self.peek() {
            match character {
                '\'' => self.quote(&mut text, plural.is_some()),
                '{' => {
                    push_text(&mut parts, &mut text);
                    parts.push(self.argument()?);
                }
                '}' if plural.is_some() => break,
                '}' => return Err(IcuError::UnbalancedBrace),
                '#' if plural.is_some() => {
                    push_text(&mut parts, &mut text);
                    parts.push(Part::Var(plural.unwrap_or_default().to_owned()));
                    self.at += 1;
                }
                _ => {
                    text.push(character);
                    self.at += 1;
                }
            }
        }

        push_text(&mut parts, &mut text);
        Ok(parts)
    }

    fn quote(&mut self, text: &mut String, plural: bool) {
        self.at += 1;

        match self.peek() {
            Some('\'') => {
                text.push('\'');
                self.at += 1;
            }
            Some(after) if matches!(after, '{' | '}' | '|') || (plural && after == '#') => {
                while let Some(quoted) = self.peek() {
                    self.at += 1;

                    if quoted != '\'' {
                        text.push(quoted);
                    } else if self.peek() == Some('\'') {
                        text.push('\'');
                        self.at += 1;
                    } else {
                        break;
                    }
                }
            }
            Some(_) | None => text.push('\''),
        }
    }

    fn argument(&mut self) -> Result<Part, IcuError> {
        self.at += 1;
        let name = self.word();
        self.skip_space();

        match self.peek() {
            Some('}') => {
                self.at += 1;
                Ok(Part::Var(name))
            }
            Some(',') => {
                self.at += 1;
                self.skip_space();
                let kind = self.word();
                self.skip_space();

                match kind.as_str() {
                    "plural" if self.peek() == Some(',') => {
                        self.at += 1;
                        self.plural(name)
                    }
                    "select" => Err(IcuError::Select),
                    _ => Err(IcuError::Argument(kind)),
                }
            }
            Some(_) | None => Err(IcuError::OpenBrace),
        }
    }

    fn plural(&mut self, var: String) -> Result<Part, IcuError> {
        let mut variants = Vec::new();

        loop {
            self.skip_space();

            match self.peek() {
                Some('}') => {
                    self.at += 1;
                    break;
                }
                Some('=') => return Err(IcuError::ExactKey),
                None => return Err(IcuError::OpenBrace),
                Some(_) => {}
            }

            let key = self.word();
            if key.starts_with("offset") {
                return Err(IcuError::Offset);
            }

            self.skip_space();
            if self.peek() != Some('{') {
                return Err(IcuError::NoBranch(key));
            }

            self.at += 1;
            let branch = self.message(Some(&var))?;
            if self.peek() != Some('}') {
                return Err(IcuError::OpenBrace);
            }

            self.at += 1;
            variants.push((key, branch));
        }

        if !variants.iter().any(|(key, _)| key == "other") {
            return Err(IcuError::NoOther);
        }

        Ok(Part::Plural(Plural { var, variants }))
    }

    fn word(&mut self) -> String {
        self.skip_space();
        let mut word = String::new();

        while let Some(character) = self.peek() {
            if character.is_alphanumeric() || matches!(character, '_' | '-' | ':') {
                word.push(character);
                self.at += 1;
            } else {
                break;
            }
        }

        word
    }

    fn skip_space(&mut self) {
        while self.peek().is_some_and(char::is_whitespace) {
            self.at += 1;
        }
    }
}

pub fn icu(parts: &[Part]) -> String {
    let mut out = String::new();
    write(&mut out, parts, false);
    out
}

/// `branch` is whether these parts are a branch of a plural, where `#` is
/// special and the closing brace follows.
fn write(out: &mut String, parts: &[Part], branch: bool) {
    for (at, part) in parts.iter().enumerate() {
        let after = match parts.get(at + 1) {
            Some(Part::Var(_) | Part::Plural(_)) => Some('{'),
            Some(Part::Text(_)) => None,
            None => branch.then_some('}'),
        };

        match part {
            Part::Text(text) => write_text(out, text, branch, after),
            Part::Var(name) => {
                out.push('{');
                out.push_str(name);
                out.push('}');
            }
            Part::Plural(Plural { var, variants }) => {
                out.push('{');
                out.push_str(var);
                out.push_str(", plural,");

                for (key, variant) in variants {
                    out.push(' ');
                    out.push_str(key);
                    out.push_str(" {");
                    write(out, variant, true);
                    out.push('}');
                }

                out.push('}');
            }
        }
    }
}

/// `after` is the ICU syntax that follows `text`.
fn write_text(out: &mut String, text: &str, plural: bool, after: Option<char>) {
    let chars: Vec<char> = text.chars().collect();

    for (at, &character) in chars.iter().enumerate() {
        let next = chars.get(at + 1).copied().or(after);
        let special =
            |letter: char| matches!(letter, '{' | '}' | '\'') || (plural && letter == '#');

        match character {
            '{' | '}' => {
                out.push('\'');
                out.push(character);
                out.push('\'');
            }
            '#' if plural => out.push_str("'#'"),
            '\'' if next.is_some_and(special) => out.push_str("''"),
            _ => out.push(character),
        }
    }
}

/// Reads an ICU message back. Refuses what Fluent here cannot hold:
/// select, offsets, exact plural keys and other argument types.
pub fn parse(written: &str) -> Result<Vec<Part>, IcuError> {
    let chars: Vec<char> = written.chars().collect();
    let mut reader = Reader { chars, at: 0 };
    let parts = reader.message(None)?;

    if reader.at < reader.chars.len() {
        return Err(IcuError::UnbalancedBrace);
    }

    Ok(parts)
}

fn push_text(parts: &mut Vec<Part>, text: &mut String) {
    if !text.is_empty() {
        parts.push(Part::Text(core::mem::take(text)));
    }
}
