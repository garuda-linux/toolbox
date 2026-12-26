//! One JSON object per line: the app writes a [`Request`] and
//! [`Answer`]s to the helper's stdin, the helper writes [`Event`]s to
//! stdout.

mod error;
mod leftover;
mod read;
#[cfg(test)]
mod tests;
mod validate;

use core::fmt;
use std::sync::Arc;

use serde::de::{DeserializeOwned, Error as _};
use serde::{Deserialize, Deserializer, Serialize};
use zeroize::Zeroize as _;

pub use self::error::{RequestError, names_older_app};
pub use self::leftover::Leftover;
pub use self::read::{ProgramAnswer, ReadKind};
use crate::{Password, RootAction, Step, StepId};

/// Bumped whenever a message changes shape. App and helper ship together,
/// so a mismatch means a broken install or a stale helper.
///
/// `messages.txt` holds the messages of this version. A test fails when
/// they change without it.
pub const PROTOCOL_VERSION: u32 = 38;

/// The most text one [`Answer::Input`] carries. The sender splits a
/// longer paste.
pub(crate) const MAX_INPUT_BYTES: usize = 64 << 10;

/// Longest line either side reads. Program output is sent in chunks well
/// below it. A config file of `MAX_CONFIG_BYTES` fits whatever it holds:
/// a control character grows sixfold as a JSON escape.
pub const MAX_LINE_BYTES: usize = 8 << 20;

pub(crate) const MAX_STEPS: usize = 256;

/// Only the end of a longer output is kept, since the newest lines matter most.
pub const MAX_READ_OUTPUT_BYTES: usize = 2 << 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Mode {
    Run,
    /// Reports every step as skipped without running it. Kept in the
    /// request because pkexec drops the caller's environment.
    DryRun,
}

/// Decoding runs [`Request::validate`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "RawRequest")]
pub struct Request {
    pub version: u32,
    pub mode: Mode,
    pub steps: Vec<Step<RootAction>>,
    /// Steps the helper waits before: it reports [`Event::Waiting`] and runs
    /// the step once the app sends [`Answer::Proceed`] for that step. Never
    /// the first step.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub gates: Vec<StepId>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawRequest {
    version: u32,
    mode: Mode,
    steps: Vec<Step<RootAction>>,
    #[serde(default)]
    gates: Vec<StepId>,
}

#[derive(Deserialize)]
struct Head {
    version: u32,
}

/// Proof that this is no dry run, which an adapter that acts or leaves the
/// machine takes. Only [`Mode::real_run`] makes one.
///
/// The few adapters without it are named in `docs/agents/architecture.md`,
/// "Dry run".
#[derive(Clone, Copy, Debug)]
pub struct RealRun(());

impl Mode {
    /// `None` in a dry run.
    pub const fn real_run(self) -> Option<RealRun> {
        match self {
            Self::Run => Some(RealRun(())),
            Self::DryRun => None,
        }
    }

    pub const fn is_dry_run(self) -> bool {
        matches!(self, Self::DryRun)
    }
}

impl Request {
    #[must_use = "a request does nothing until it is sent"]
    pub const fn new(mode: Mode, steps: Vec<Step<RootAction>>) -> Self {
        Self {
            version: PROTOCOL_VERSION,
            mode,
            steps,
            gates: Vec::new(),
        }
    }

    /// Names inside the actions are checked while decoding, so a request
    /// that parses is safe to run.
    ///
    /// # Errors
    ///
    /// [`RequestError`] for a malformed line or a request that breaks a
    /// rule of [`Request::validate`].
    pub fn parse(line: &str) -> Result<Self, RequestError> {
        let malformed = |error: DecodeError| RequestError::Decode(Arc::new(error));

        // The version first: another version's actions may be unknown here.
        let Head { version } = decode(line).map_err(malformed)?;

        if version != PROTOCOL_VERSION {
            return Err(RequestError::VersionMismatch {
                expected: PROTOCOL_VERSION,
                got: version,
            });
        }

        // Through the raw form, so a broken rule stays its own error.
        let raw: RawRequest = decode(line).map_err(malformed)?;

        Self::try_from(raw)
    }

    /// A dry run needs none: nothing runs.
    pub fn secret_steps(&self) -> Vec<StepId> {
        match self.mode {
            Mode::DryRun => Vec::new(),
            Mode::Run => self
                .steps
                .iter()
                .filter(|step| step.action.needs_secret())
                .map(|step| step.id)
                .collect(),
        }
    }

    /// # Errors
    ///
    /// [`RequestError::MissingSecret`] when no such step takes a secret.
    pub fn attach_secret(&mut self, step: StepId, secret: Password) -> Result<(), RequestError> {
        let taken = self
            .steps
            .iter_mut()
            .find(|candidate| candidate.id == step)
            .is_some_and(|candidate| candidate.action.attach_secret(secret));

        if taken {
            Ok(())
        } else {
            Err(RequestError::MissingSecret(step))
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum Event {
    Accepted,
    /// Another helper still runs a plan, such as one whose app was killed.
    /// This one starts its first step once that one ended. Comes before
    /// [`Event::Accepted`].
    OthersRun,
    Rejected {
        reason: String,
    },
    /// The helper holds before this step until the app answers
    /// [`Answer::Proceed`], [`Answer::Cancel`] or [`Answer::Finish`].
    Waiting {
        step: StepId,
    },
    Started {
        step: StepId,
    },
    /// Raw terminal output, decoded as lossy UTF-8.
    Output {
        step: StepId,
        data: String,
    },
    Finished {
        step: StepId,
        outcome: Outcome,
    },
    Done,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "result", rename_all = "kebab-case")]
pub enum Outcome {
    Succeeded,
    Failed {
        cause: Failure,
        /// The cleanup that failed too, so the next repair's refusal has a
        /// cause. Empty for most steps, and then left off the line.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        cleanup_failed: Vec<Leftover>,
    },
    /// Also for a dry run, or an empty target query.
    Skipped,
    Cancelled,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum Failure {
    ExitCode {
        code: i32,
    },
    Signal {
        signal: i32,
    },
    /// No exit code says why: the program did not start, a builtin failed,
    /// a check refused, or the program said in its output that it did not
    /// do its work. The step's output says why.
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TerminalSize {
    pub columns: u16,
    pub rows: u16,
}

impl From<(u16, u16)> for TerminalSize {
    fn from((columns, rows): (u16, u16)) -> Self {
        Self { columns, rows }
    }
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case", deny_unknown_fields)]
pub enum Answer {
    Input {
        #[serde(deserialize_with = "capped_input")]
        data: String,
    },
    Resize {
        size: TerminalSize,
    },
    Cancel,
    /// An [`Answer::Cancel`] after it still stops the running step.
    Finish,
    /// Goes on past the gate the helper waits at. The helper passes a gate
    /// only for the step it sent in [`Event::Waiting`].
    Proceed {
        step: StepId,
    },
}

/// Typed text can be a password, so it is left out.
impl fmt::Debug for Answer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Input { data: _ } => f.debug_struct("Input").finish_non_exhaustive(),
            Self::Resize { size } => f.debug_struct("Resize").field("size", size).finish(),
            Self::Cancel => f.write_str("Cancel"),
            Self::Finish => f.write_str("Finish"),
            Self::Proceed { step } => f.debug_struct("Proceed").field("step", step).finish(),
        }
    }
}

impl Answer {
    /// The longest answer line. An input of [`MAX_INPUT_BYTES`] grows at
    /// most sixfold as JSON escapes, and 256 bytes hold the rest.
    pub const MAX_LINE_BYTES: usize = 6 * MAX_INPUT_BYTES + 256;

    /// Splits an input longer than [`MAX_INPUT_BYTES`] into several parts,
    /// cut between characters, which the program reads as one stream.
    pub fn parts(self) -> Vec<Self> {
        let Self::Input { mut data } = self else {
            return vec![self];
        };
        if data.len() <= MAX_INPUT_BYTES {
            return vec![Self::Input { data }];
        }

        let mut parts = Vec::new();
        let mut rest = data.as_str();

        while !rest.is_empty() {
            let end = rest.floor_char_boundary(MAX_INPUT_BYTES);
            let (part, tail) = rest.split_at(end);

            parts.push(Self::Input {
                data: part.to_owned(),
            });
            rest = tail;
        }

        data.zeroize();

        parts
    }
}

#[derive(Debug, thiserror::Error)]
pub enum DecodeError {
    #[error("line of {length} bytes exceeds the limit of {limit}")]
    TooLong { length: usize, limit: usize },
    #[error(transparent)]
    Json(#[from] serde_json::Error),
}

/// Never quotes the text: it may be a password typed at a prompt.
fn capped_input<'de, D>(deserializer: D) -> Result<String, D::Error>
where
    D: Deserializer<'de>,
{
    let data = String::deserialize(deserializer)?;

    if data.len() > MAX_INPUT_BYTES {
        return Err(D::Error::custom(format_args!(
            "input of {} bytes exceeds the limit of {MAX_INPUT_BYTES}",
            data.len()
        )));
    }

    Ok(data)
}

/// # Errors
///
/// Only when `message` cannot be serialized, which the types here never do.
pub fn encode<T>(message: &T) -> Result<String, serde_json::Error>
where
    T: Serialize,
{
    let mut line = serde_json::to_string(message)?;
    line.push('\n');
    Ok(line)
}

/// # Errors
///
/// [`DecodeError`] for an overlong line or invalid JSON.
pub fn decode<T>(line: &str) -> Result<T, DecodeError>
where
    T: DeserializeOwned,
{
    decode_within(line, MAX_LINE_BYTES)
}

fn decode_within<T>(line: &str, limit: usize) -> Result<T, DecodeError>
where
    T: DeserializeOwned,
{
    if line.len() > limit {
        return Err(DecodeError::TooLong {
            length: line.len(),
            limit,
        });
    }

    Ok(serde_json::from_str(line)?)
}
