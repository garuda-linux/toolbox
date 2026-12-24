//! What the window keeps across starts, in `state.json` of the app's state
//! folder. eframe's `app.ron` keeps only the window's size and egui's
//! memory, as eframe writes it in place, not atomically.

#[cfg(test)]
mod tests;

use std::io::{self, ErrorKind};
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::page::PageId;
use crate::settings::{MotionChoice, ThemeChoice};
use crate::zoom::Zoom;

/// What survives a restart. Everything else is rebuilt from the system.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default)]
pub struct WindowState {
    pub page: PageId,
    pub sidebar_expanded: bool,
    /// Not kept: a finished run's Console says nothing at the next start,
    /// and an empty one would cover the page. Its height is egui's memory.
    #[serde(skip)]
    pub console_open: bool,
    pub theme: ThemeChoice,
    pub motion: MotionChoice,
    /// The pages used last, newest first, for Home's shortcuts.
    pub recent: Vec<PageId>,
    /// The Setup Assistant reached its end once.
    pub setup_finished: bool,
    pub zoom: Zoom,
}

impl Default for WindowState {
    fn default() -> Self {
        Self {
            page: PageId::default(),
            sidebar_expanded: true,
            console_open: false,
            theme: ThemeChoice::default(),
            motion: MotionChoice::default(),
            recent: Vec::new(),
            setup_finished: false,
            zoom: Zoom::default(),
        }
    }
}

/// The state in `path`, `None` without the file. A file that cannot be
/// read gives the defaults, as an older state would surprise more.
pub fn read(path: &Path) -> Option<WindowState> {
    let text = match toolbox_fs::read_regular(path) {
        Ok(text) => text,
        Err(error) if error.kind() == ErrorKind::NotFound => return None,
        Err(error) => {
            tracing::warn!(
                "{} is unreadable, the window starts afresh: {error}",
                path.display()
            );
            return Some(WindowState::default());
        }
    };

    Some(serde_json::from_str(&text).unwrap_or_else(|error| {
        tracing::warn!(
            "{} is broken, the window starts afresh: {error}",
            path.display()
        );
        WindowState::default()
    }))
}

/// Replaces the file at `path` whole, so a crash leaves the old state or
/// the new one.
///
/// # Errors
///
/// When the folder, the temporary file or the rename fails.
pub fn write(path: &Path, state: &WindowState) -> io::Result<()> {
    let bytes = serde_json::to_vec_pretty(state).map_err(io::Error::other)?;
    toolbox_config::write_atomic(path, &bytes)
}
