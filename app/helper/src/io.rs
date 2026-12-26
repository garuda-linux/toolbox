#[cfg(test)]
mod tests;

use std::fmt;
use std::io::{self, BufRead, Read as _, Write as _};
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver};

use toolbox_exec::EventSink;
use toolbox_plan::protocol::{
    Answer, Event, MAX_LINE_BYTES, Request, RequestError, decode, encode,
};
use toolbox_plan::{InvalidSecretLineError, MAX_PASSWORD_BYTES, parse_secret_line};
use zeroize::{Zeroize as _, Zeroizing};

/// Room for `secret <step> ` and the newline around a password.
const SECRET_LINE_OVERHEAD: usize = 32;

const USAGE_EXIT: u8 = 2;

/// A full queue holds the reader back, so the app waits and the root
/// helper's memory stays bounded whatever the app sends.
pub const ANSWER_QUEUE: usize = 64;

enum AnswerLine {
    Line(Zeroizing<String>),
    Rejected(&'static str),
    End,
}

/// Flushed per line, so the app sees output as it happens.
pub struct StdoutSink;

impl EventSink for StdoutSink {
    fn send(&mut self, event: Event) {
        let written = encode(&event)
            .map_err(io::Error::other)
            .and_then(|line| print_line(&line));

        if let Err(error) = written {
            note(&format!("cannot report to the app: {error}"));
        }
    }
}

/// # Errors
///
/// [`RequestError`] for a missing, overlong, malformed or invalid request.
pub fn read_request<R>(input: &mut R) -> Result<Request, RequestError>
where
    R: BufRead,
{
    let line = read_line(input)
        .map_err(|error| RequestError::Read(Arc::new(error)))?
        .ok_or(RequestError::Empty)?;

    Request::parse(&line)
}

/// The lines follow the request and are no JSON, so no decoder or log ever sees them.
///
/// # Errors
///
/// [`RequestError::MissingSecret`] naming the step whose line is missing,
/// malformed or meant for another step, [`RequestError::InvalidSecret`]
/// when its secret breaks a rule. The line itself is never quoted.
pub fn read_secrets<R>(input: &mut R, request: &mut Request) -> Result<(), RequestError>
where
    R: BufRead,
{
    for step in request.secret_steps() {
        let missing = RequestError::MissingSecret(step);
        let line = read_secret_line(input).ok_or_else(|| missing.clone())?;
        let (named, secret) = parse_secret_line(line).map_err(|error| match error {
            InvalidSecretLineError::Malformed => missing.clone(),
            InvalidSecretLineError::Password(why) => RequestError::InvalidSecret { step, why },
        })?;

        if named != step {
            return Err(missing);
        }

        request.attach_secret(step, secret)?;
    }

    Ok(())
}

/// One raw line, newline included, `None` when it is missing, cut off or
/// longer than any secret line can be. What was read is overwritten then.
/// A rejected line is drained to the next newline, so its tail never
/// becomes the next step's secret.
fn read_secret_line<R>(input: &mut R) -> Option<Vec<u8>>
where
    R: BufRead,
{
    let limit = MAX_PASSWORD_BYTES.saturating_add(SECRET_LINE_OVERHEAD);

    // Sized up front: growing would leave a copy of the secret in freed
    // memory.
    let mut line = Vec::with_capacity(limit);
    let read = input
        .by_ref()
        .take(u64::try_from(limit).unwrap_or(u64::MAX))
        .read_until(b'\n', &mut line);

    if read.is_ok() && line.ends_with(b"\n") {
        Some(line)
    } else {
        line.zeroize();
        drain_line(input);
        None
    }
}

/// Discards bytes to the next newline or the end of input, so an overlong
/// line leaves nothing for the next read. Nothing is copied out of the
/// reader, whose own buffer is wiped as it is consumed.
fn drain_line<R>(input: &mut R)
where
    R: BufRead,
{
    loop {
        let (used, done) = match input.fill_buf() {
            Ok([]) | Err(_) => return,
            Ok(buffer) => buffer
                .iter()
                .position(|&byte| byte == b'\n')
                .map_or((buffer.len(), false), |end| (end.saturating_add(1), true)),
        };

        input.consume(used);

        if done {
            return;
        }
    }
}

/// Reads on a thread until stdin closes. The closed channel tells the runner
/// the app is gone. `before_read` sees the input before each line, when every
/// answer before it is in the channel.
pub fn spawn_answer_reader<R>(
    mut input: R,
    before_read: impl Fn(&R) + Send + 'static,
) -> Receiver<Answer>
where
    R: BufRead + Send + 'static,
{
    let (sender, receiver) = mpsc::sync_channel(ANSWER_QUEUE);

    let reader = std::thread::Builder::new()
        .name("answers".to_owned())
        .spawn(move || {
            loop {
                before_read(&input);
                match read_answer_line(&mut input) {
                    Ok(AnswerLine::Line(line)) => match decode::<Answer>(&line) {
                        Ok(answer) => {
                            if sender.send(answer).is_err() {
                                return;
                            }
                        }
                        // Without the decoder's message: it may quote what it read.
                        Err(_) => note("ignoring an unreadable answer"),
                    },
                    Ok(AnswerLine::Rejected(reason)) => {
                        note(&format!("ignoring an answer: {reason}"));
                    }
                    Ok(AnswerLine::End) | Err(_) => return,
                }
            }
        });

    // Without the thread the channel is closed at once, so the runner
    // stops as it does when the app goes away.
    if reader.is_err() {
        note("cannot start the thread that reads answers");
    }

    receiver
}

/// A line that is too long or not UTF-8 is rejected and skipped. A line cut
/// at the limit is drained to its newline, so its tail never becomes an answer.
fn read_answer_line<R>(input: &mut R) -> io::Result<AnswerLine>
where
    R: BufRead,
{
    let room = Answer::MAX_LINE_BYTES.saturating_add(1);

    // Sized up front: growing would leave copies of typed keys in freed
    // memory.
    let mut line = Vec::with_capacity(room);

    if input
        .by_ref()
        .take(u64::try_from(room).unwrap_or(u64::MAX))
        .read_until(b'\n', &mut line)?
        == 0
    {
        return Ok(AnswerLine::End);
    }
    if line.len() > Answer::MAX_LINE_BYTES {
        if !line.ends_with(b"\n") {
            drain_line(input);
        }

        line.zeroize();

        return Ok(AnswerLine::Rejected("line too long"));
    }

    match String::from_utf8(line) {
        Ok(mut text) => {
            text.truncate(text.trim_end_matches(['\n', '\r']).len());
            Ok(AnswerLine::Line(Zeroizing::new(text)))
        }
        Err(error) => {
            error.into_bytes().zeroize();

            Ok(AnswerLine::Rejected("line is not UTF-8"))
        }
    }
}

/// Longer lines than the protocol allows are an error, never buffered whole.
fn read_line<R>(input: &mut R) -> io::Result<Option<String>>
where
    R: BufRead,
{
    let mut line = String::new();
    let limit = u64::try_from(MAX_LINE_BYTES)
        .unwrap_or(u64::MAX)
        .saturating_add(1);

    let read = input.by_ref().take(limit).read_line(&mut line)?;

    if read == 0 {
        return Ok(None);
    }
    if line.len() > MAX_LINE_BYTES {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "line too long"));
    }

    Ok(Some(line.trim_end_matches(['\n', '\r']).to_owned()))
}

/// # Errors
///
/// When stdout is closed.
pub fn print_line(line: &str) -> io::Result<()> {
    let mut stdout = io::stdout().lock();

    stdout.write_all(line.as_bytes())?;
    stdout.flush()
}

/// Prints the answer line of a read, or [`note`]s why there is none
/// (`what` names the read) and fails.
pub fn print_answer<E>(answer: Result<String, E>, what: &str) -> ExitCode
where
    E: fmt::Display,
{
    let failure = match answer.map(|line| print_line(&line)) {
        Ok(Ok(())) => return ExitCode::SUCCESS,
        Ok(Err(error)) => error.to_string(),
        Err(error) => error.to_string(),
    };

    note(&format!("{what}: {failure}"));

    ExitCode::FAILURE
}

/// A line on stderr, which the app adds to its log. Root has no log file.
pub fn note(message: &str) {
    // Nothing else could report a broken stderr.
    writeln!(io::stderr(), "garuda-toolbox-helper: {message}").ok();
}

pub fn refuse(message: &str) -> ExitCode {
    note(message);

    ExitCode::from(USAGE_EXIT)
}
