//! Opens web links in the desktop's browser and says so when one does not
//! open. egui's own `open_url` reports no failure, so a click that did
//! nothing would go unnoticed.
//!
//! `xdg-open` runs on a thread of its own: it may start the browser itself
//! and wait for it to close, so it gets no deadline that would kill it.
//! Its stderr goes to a file, as a pipe would end a browser it started by
//! SIGPIPE once nobody reads it.

#[cfg(test)]
mod tests;

use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::Arc;

use egui::{Context, Id};
use toolbox_config::Paths;
use toolbox_gui_kit::toasts::{self, raise};
use toolbox_system::file_url;

use crate::launch::StderrFile;
use crate::{i18n, log_folder};

/// How many of its last stderr lines a failed `xdg-open` leaves in the log.
const ERROR_LINES: usize = 5;

pub trait Opener: Send + Sync {
    fn open(&self, url: &str) -> bool;
}

#[derive(Clone, Copy, Debug)]
pub struct XdgOpen;

impl Opener for XdgOpen {
    fn open(&self, url: &str) -> bool {
        let stderr = log_folder::log_dir(&Paths::from_process()).and_then(|dir| {
            StderrFile::create(&dir, "xdg-open")
                .inspect_err(|error| {
                    tracing::debug!("xdg-open runs without a file for its errors: {error}");
                })
                .ok()
        });

        let (file, errors_to) = stderr.map_or_else(
            || (None, Stdio::null()),
            |(file, handle)| (Some(file), Stdio::from(handle)),
        );

        let status = Command::new("xdg-open")
            .arg(url)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(errors_to)
            .status();

        match status {
            Ok(status) if status.success() => {
                if let Some(file) = file {
                    file.remove();
                }

                true
            }
            Ok(status) => {
                let lines = file
                    .map(|file| file.finish(ERROR_LINES))
                    .unwrap_or_default();

                let errors = logged_errors(url, &lines.join("\n"));
                tracing::warn!(code = ?status.code(), errors = errors.as_deref(), "xdg-open failed");
                false
            }
            Err(error) => {
                if let Some(file) = file {
                    file.remove();
                }

                tracing::warn!("xdg-open did not run: {error}");
                false
            }
        }
    }
}

/// What of the opener's errors may reach the log. A query or fragment can
/// carry a key, such as the one of a paste link, and the opener may echo
/// it in a form that no replacement catches.
fn logged_errors(url: &str, errors: &str) -> Option<String> {
    if url.contains(['?', '#']) {
        return None;
    }

    Some(errors.trim().replace(url, "<url>"))
}

#[cfg(any(test, feature = "testing"))]
pub fn install(ctx: &Context, opener: Arc<dyn Opener>) {
    ctx.data_mut(|data| data.insert_temp(opener_id(), opener));
}

/// Anything else is refused: it could be read as an option of the opener.
pub fn open(ctx: &Context, url: &str) {
    let web = url.starts_with("https://") || url.starts_with("http://");
    if !web {
        tracing::warn!("not a web link, not opened: {url}");
        failed(ctx);
        return;
    }

    launch(ctx, url.to_owned());
}

pub fn open_file(ctx: &Context, path: &Path) {
    launch(ctx, file_url(path));
}

fn launch(ctx: &Context, url: String) {
    let opener = ctx
        .data(|data| data.get_temp::<Arc<dyn Opener>>(opener_id()))
        .unwrap_or_else(|| Arc::new(XdgOpen));

    let ctx = ctx.clone();
    let spawned = std::thread::Builder::new()
        .name("open link".to_owned())
        .spawn(move || {
            if !opener.open(&url) {
                failed(&ctx);
            }
        });

    if let Err(error) = spawned {
        tracing::warn!("no thread to open a link: {error}");
    }
}

fn failed(ctx: &Context) {
    raise(
        ctx,
        toasts::Kind::Error,
        i18n::text(ctx, "toast-link-failed"),
    );
    ctx.request_repaint();
}

fn opener_id() -> Id {
    Id::unique("toolbox_gui::links::opener")
}
