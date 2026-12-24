//! The question before a change. Without a terminal nobody can answer, so a
//! change needs `--yes` there. A change with a risk wants its name typed.

#[cfg(test)]
mod tests;

use std::borrow::Cow;

use crate::exit::Exit;

/// The question a change asks when nothing else is said.
pub const CONTINUE: &str = "Continue? [y/N] ";

/// The signals that stop a command as Ctrl+C does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, strum::VariantArray)]
pub enum Signal {
    Interrupt,
    Terminate,
    HangUp,
    /// Ctrl+\.
    Quit,
}

/// A signal came at a question. The command ends with the signal's exit
/// code and nothing is carried out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Interrupted(pub Signal);

impl Signal {
    /// The code a shell reports for a command this signal ended: 128 and
    /// the signal's number.
    pub const fn exit(self) -> Exit {
        match self {
            Self::Interrupt => Exit::Interrupted,
            Self::Terminate => Exit::Terminated,
            Self::HangUp => Exit::HungUp,
            Self::Quit => Exit::Quit,
        }
    }
}

/// The terminal the question is asked on. A port, so the tests need none.
pub trait Prompt {
    fn is_terminal(&self) -> bool;

    /// The answer's line, `None` once the input is closed.
    fn ask(&mut self, question: &str) -> Option<String>;

    /// A secret typed after `question` without echo. `None` when it
    /// cannot be read so, never an echoed fallback.
    ///
    /// # Errors
    ///
    /// [`Interrupted`] when Ctrl+C or another signal stopped the question.
    fn secret(&mut self, _question: &str) -> Result<Option<String>, Interrupted> {
        Ok(None)
    }

    /// The first line of standard input, for `--password-stdin`.
    ///
    /// # Errors
    ///
    /// [`NoLine`] when no line came, or a longer one than a secret takes.
    fn line(&mut self) -> Result<String, NoLine> {
        Err(NoLine::Missing)
    }
}

/// Why [`Prompt::line`] gave no line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoLine {
    /// The input ended first, could not be read or held no text.
    Missing,
    /// The line holds more bytes than a secret may.
    TooLong,
}

/// Whether the question is still to be asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Asking {
    /// `--yes` answered it.
    Given,
    Ask,
}

impl Asking {
    pub const fn of_yes(yes: bool) -> Self {
        if yes { Self::Given } else { Self::Ask }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Consent {
    Given,
    Declined,
    NeedsYes,
}

impl Consent {
    /// The exit code when nothing is carried out.
    pub const fn exit(self) -> Option<Exit> {
        match self {
            Self::Given => None,
            Self::Declined => Some(Exit::Declined),
            Self::NeedsYes => Some(Exit::NeedsYes),
        }
    }
}

/// A change that wants its name typed instead of `y`, and the risk the
/// question names before it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Typed {
    pub name: String,
    pub risk: Cow<'static, str>,
}

impl Typed {
    /// A removal, which nothing brings back.
    pub fn removal(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            risk: Cow::Borrowed("This cannot be undone."),
        }
    }
}

/// `question` asks for `y`, unless `typed` names a destructive change,
/// which wants that name as the answer.
pub fn consent(
    prompt: &mut dyn Prompt,
    asking: Asking,
    question: &str,
    typed: Option<&Typed>,
) -> Consent {
    if asking == Asking::Given {
        return Consent::Given;
    }

    if !prompt.is_terminal() {
        return Consent::NeedsYes;
    }

    let agreed = match typed {
        Some(Typed { name, risk }) => prompt
            .ask(&format!("{risk} Type {name} to go on: "))
            .is_some_and(|answer| answer.trim() == name),
        None => prompt.ask(question).is_some_and(|answer| {
            let answer = answer.trim();
            answer.eq_ignore_ascii_case("y") || answer.eq_ignore_ascii_case("yes")
        }),
    };

    if agreed {
        Consent::Given
    } else {
        Consent::Declined
    }
}
