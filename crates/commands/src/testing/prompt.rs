use std::collections::VecDeque;
use std::sync::Arc;

use toolbox_cli::confirm::{Interrupted, NoLine, Prompt, Signal};

use crate::interrupt::Presses;

/// What a [`Scripted`] prompt gives to one question.
#[derive(Debug)]
pub enum Reply {
    Answer(&'static str),
    Secret(&'static str),
    /// The first line of standard input.
    Line(&'static str),
    /// The input ends in place of an answer or a secret.
    Closed,
    /// A signal stops the question for a secret.
    Stopped(Signal),
    /// Yes, but a SIGTERM came while the question waited.
    Terminated(Arc<Presses>),
}

/// A prompt that gives its replies in turn. A question without a reply fails
/// the test, and so does a reply no question took.
pub struct Scripted {
    terminal: bool,
    replies: VecDeque<Reply>,
    asked: Vec<String>,
}

impl Scripted {
    /// A terminal with these replies.
    pub fn new(replies: impl IntoIterator<Item = Reply>) -> Self {
        Self::on(true, replies)
    }

    fn on(terminal: bool, replies: impl IntoIterator<Item = Reply>) -> Self {
        Self {
            terminal,
            replies: replies.into_iter().collect(),
            asked: Vec::new(),
        }
    }

    /// `line` on standard input, and no terminal.
    pub fn piped(line: &'static str) -> Self {
        Self::on(false, [Reply::Line(line)])
    }

    pub fn asked(&self) -> &[String] {
        &self.asked
    }

    fn reply(&mut self, question: &str) -> Reply {
        self.asked.push(question.to_owned());
        self.replies
            .pop_front()
            .unwrap_or_else(|| panic!("asked without a reply: {question}"))
    }
}

impl Prompt for Scripted {
    fn is_terminal(&self) -> bool {
        self.terminal
    }

    fn ask(&mut self, question: &str) -> Option<String> {
        match self.reply(question) {
            Reply::Answer(answer) => Some(answer.to_owned()),
            Reply::Closed => None,
            Reply::Terminated(presses) => {
                presses.signal(Signal::Terminate);

                Some("y\n".to_owned())
            }
            other @ (Reply::Secret(_) | Reply::Line(_) | Reply::Stopped(_)) => {
                panic!("{other:?} is no answer to: {question}")
            }
        }
    }

    fn secret(&mut self, question: &str) -> Result<Option<String>, Interrupted> {
        if !self.terminal {
            return Ok(None);
        }

        match self.reply(question) {
            Reply::Secret(secret) => Ok(Some(secret.to_owned())),
            Reply::Closed => Ok(None),
            Reply::Stopped(signal) => Err(Interrupted(signal)),
            other @ (Reply::Answer(_) | Reply::Line(_) | Reply::Terminated(_)) => {
                panic!("{other:?} is no secret for: {question}")
            }
        }
    }

    fn line(&mut self) -> Result<String, NoLine> {
        match self.reply("standard input") {
            Reply::Line(line) => Ok(line.to_owned()),
            other @ (Reply::Answer(_)
            | Reply::Secret(_)
            | Reply::Closed
            | Reply::Stopped(_)
            | Reply::Terminated(_)) => panic!("{other:?} is no line of standard input"),
        }
    }
}

impl Drop for Scripted {
    fn drop(&mut self) {
        if !std::thread::panicking() {
            assert!(self.replies.is_empty(), "never asked: {:?}", self.replies);
        }
    }
}

/// A terminal that gives `answers` in turn.
pub fn terminal(answers: &[&'static str]) -> Scripted {
    Scripted::new(answers.iter().copied().map(Reply::Answer))
}

pub fn without_terminal() -> Scripted {
    Scripted::on(false, [])
}
