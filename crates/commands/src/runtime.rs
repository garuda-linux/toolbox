//! The tokio runtime of a command.

#[cfg(test)]
mod tests;

use tokio::runtime::{Builder, Runtime};

/// One worker thread, as a command waits for one thing at a time. tokio
/// panics when a worker cannot be started, and its unwinding then waits
/// without end for the workers that did start.
pub fn one_worker() -> Option<Runtime> {
    Builder::new_multi_thread()
        .worker_threads(1)
        .enable_all()
        .build()
        .inspect_err(|error| tracing::error!("no runtime for the command: {error}"))
        .ok()
}
