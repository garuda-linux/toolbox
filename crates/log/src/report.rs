//! The log's own problems, told outside the log.

#[cfg(test)]
mod tests;

use std::io::{self, Write as _};
use std::sync::OnceLock;

static TELL: OnceLock<Tell> = OnceLock::new();

type Tell = Box<dyn Fn(&str) + Send + Sync>;

/// Has `tell` say what the log cannot do, in the form of the program's own
/// output. The first call counts.
///
/// `tell` runs on the thread that logged and under the log's lock, so it
/// neither logs nor waits for another thread.
pub fn report_to(tell: impl Fn(&str) + Send + Sync + 'static) {
    if TELL.set(Box::new(tell)).is_err() {
        tracing::debug!("the log's problems are told elsewhere already");
    }
}

/// One `warning:` line on standard error unless [`report_to`] was called.
/// It never touches the log file.
pub fn report(message: &str) {
    match TELL.get() {
        Some(tell) => tell(message),
        None => {
            write!(io::stderr(), "{}", warning_line(message)).ok();
        }
    }
}

/// Plain, as this crate knows neither the terminal nor `--color`.
fn warning_line(message: &str) -> String {
    format!("warning: {message}\n")
}
