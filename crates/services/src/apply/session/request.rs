//! What a session writes to its helper.

use tokio::io::AsyncWriteExt as _;
use tokio::net::UnixStream;
use toolbox_plan::protocol::{Answer, Request, encode};
use zeroize::{Zeroize as _, Zeroizing};

/// The request and what goes right behind it. A request above the socket's
/// buffer waits until the helper reads, and a stop may come until then.
///
/// The helper asks once, right behind the secrets, whether a stop lies
/// there. So the end of the request's line stays here until all before it
/// went, and goes in one write with everything that came until then.
pub(super) struct Outgoing {
    request: Zeroizing<Vec<u8>>,
    behind: Zeroizing<Vec<u8>>,
    sent: usize,
}

impl Outgoing {
    /// `None` for a request that cannot be written as a line.
    pub(super) fn new(request: &Request) -> Option<Self> {
        let mut line = encode(request)
            .inspect_err(|error| tracing::warn!("request to the helper not sent: {error}"))
            .ok()?
            .into_bytes();

        let end = line.pop()?;

        let mut outgoing = Self {
            request: Zeroizing::new(line),
            behind: Zeroizing::new(vec![end]),
            sent: 0,
        };

        outgoing.push_secrets(request);
        Some(outgoing)
    }

    /// The secret of every step that needs one, each on its own line after
    /// the request and outside its JSON, so no encoder, decoder or log on
    /// either side handles it. A dry run sends none.
    fn push_secrets(&mut self, request: &Request) {
        let needed = request.secret_steps();
        for step in &request.steps {
            if needed.contains(&step.id)
                && let Some(secret) = step.action.secret()
            {
                self.push(secret.wire_line(step.id).expose());
            }
        }
    }

    pub(super) fn push(&mut self, bytes: &[u8]) {
        self.behind = joined(&self.behind, bytes);
    }

    /// Writes the next part, `false` once nothing is left or the helper is
    /// gone. Its exit tells the rest. Nothing is lost when this is dropped
    /// before its end.
    pub(super) async fn write(&mut self, stdin: &mut UnixStream) -> bool {
        let part = match self.request.get(self.sent..) {
            Some(rest) if !rest.is_empty() => rest,
            Some(_) | None => self
                .behind
                .get(self.sent - self.request.len()..)
                .unwrap_or_default(),
        };

        if part.is_empty() {
            return false;
        }

        match stdin.write(part).await {
            Ok(written) => {
                self.sent += written;
                written > 0
            }
            Err(error) => {
                tracing::debug!("cannot write to the helper: {error}");
                false
            }
        }
    }
}

/// The lines of `answer`, in parts: the helper refuses an input above its
/// limit.
pub(super) fn lines_of(answer: Answer) -> Zeroizing<Vec<u8>> {
    let mut lines = Zeroizing::new(Vec::new());
    for mut part in answer.parts() {
        match encode(&part).map(Zeroizing::new) {
            Ok(line) => lines = joined(&lines, line.as_bytes()),
            Err(error) => tracing::warn!("answer to the helper not sent: {error}"),
        }

        if let Answer::Input { data } = &mut part {
            data.zeroize();
        }
    }

    lines
}

/// Sized up front: growing would leave a copy of a password in freed memory.
fn joined(first: &[u8], second: &[u8]) -> Zeroizing<Vec<u8>> {
    let mut both = Zeroizing::new(Vec::with_capacity(first.len() + second.len()));
    both.extend_from_slice(first);
    both.extend_from_slice(second);
    both
}

/// A failed write means the helper is gone. Its exit tells the rest.
pub(super) async fn write(stdin: &mut UnixStream, bytes: &[u8]) {
    if let Err(error) = stdin.write_all(bytes).await {
        tracing::debug!("cannot write to the helper: {error}");
    }
}
