//! The Settings page's data: what it changes and where that is kept.
//!
//! Theme and reduced motion are kept with the window state, the colour
//! schemes in the file, so the command line reaches them. Both files and
//! the autostart link are written on a thread of their own, so a slow disk
//! never holds a frame.

#[cfg(any(test, feature = "testing"))]
pub mod testing;
#[cfg(test)]
mod tests;

use core::sync::atomic::{AtomicBool, Ordering};
use std::borrow::Cow;
use std::io;
use std::path::PathBuf;
use std::sync::mpsc::{Sender, channel};
use std::thread::JoinHandle;

use egui::Context;
use serde::{Deserialize, Serialize};
use toolbox_catalog::SchemeMode;
use toolbox_config::{
    Autostart, Language, LogLevel, RefreshInterval, SettingChange, Settings, SettingsError,
};
use toolbox_gui_kit::palette::Palettes;
use toolbox_gui_kit::toasts::{self, raise};
use toolbox_plan::{SchemeId, Toggle};

use crate::command::{AppCommand, Command};
use crate::i18n;
use crate::window_state::{self, WindowState};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThemeChoice {
    #[default]
    FollowDesktop,
    Dark,
    Light,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum MotionChoice {
    #[default]
    FollowSystem,
    Reduced,
    Full,
}

/// A change on the Settings page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SettingsCommand {
    Language(Option<Language>),
    Theme(ThemeChoice),
    /// The scheme of one mode, `None` takes the desktop's colours.
    Scheme(SchemeMode, Option<SchemeId>),
    Motion(MotionChoice),
    StartAtLogin(Toggle),
    Refresh(RefreshInterval),
    UserUnits(Toggle),
    CopyReports(Toggle),
    Aur(Toggle),
    BlurDesktop(Toggle),
    LogLevel(LogLevel),
}

impl From<SettingsCommand> for Command {
    fn from(command: SettingsCommand) -> Self {
        Self::App(AppCommand::Setting(command))
    }
}

pub trait SettingsStore: Send + Sync + core::fmt::Debug {
    fn save(&self, change: SettingChange);
    fn set_autostart(&self, on: bool);
    /// The window's state as it is now, replacing what was kept.
    fn keep_state(&self, state: WindowState);
}

/// `settings.toml`, the window's state and the autostart link, written by
/// one thread in the order the changes came. Dropping it waits for the
/// writes, so a change just before quitting still lands.
#[derive(Debug)]
pub struct FileStore {
    /// `None` only while the store is dropped.
    jobs: Option<Sender<Job>>,
    worker: Option<JoinHandle<()>>,
    /// The window to tell of a failure.
    ctx: Context,
    /// The user knows that the thread is gone, as every later change
    /// would raise the same note.
    loss_told: AtomicBool,
}

#[derive(Debug)]
enum Job {
    Save(SettingChange),
    Autostart(bool),
    State(WindowState),
}

#[derive(Debug, thiserror::Error)]
enum NotSavedError {
    #[error(transparent)]
    Settings(#[from] SettingsError),
    #[error(transparent)]
    Autostart(io::Error),
    #[error("{}: {error}", file.display())]
    State { file: PathBuf, error: io::Error },
}

impl FileStore {
    /// A failure to save raises a note in `ctx`'s window. Without a
    /// `state` file the window's state stays in memory.
    pub fn new(path: PathBuf, state: Option<PathBuf>, autostart: Autostart, ctx: Context) -> Self {
        // toolbox-lint: allow(unbounded-channel) The frame sends one job for each change of the user and must not wait for the disk.
        let (jobs, queue) = channel::<Job>();
        let window = ctx.clone();
        let worker = std::thread::Builder::new()
            .name("settings".to_owned())
            .spawn(move || {
                let mut state_told = false;
                for job in queue {
                    let (failed, tell) = match job {
                        Job::Save(change) => (
                            Settings::update(&path, |settings| change.apply(settings))
                                .map_err(NotSavedError::from)
                                .err(),
                            true,
                        ),
                        Job::Autostart(on) => {
                            let done = if on {
                                autostart.enable()
                            } else {
                                autostart.disable()
                            };

                            (done.map_err(NotSavedError::Autostart).err(), true)
                        }
                        // The state is kept at every change of it, so an
                        // unwritable folder would raise a note each time.
                        Job::State(kept) => {
                            let failed = state.as_deref().and_then(|file| {
                                window_state::write(file, &kept)
                                    .map_err(|error| NotSavedError::State {
                                        file: file.to_path_buf(),
                                        error,
                                    })
                                    .err()
                            });

                            let tell = !state_told;
                            state_told |= failed.is_some();
                            (failed, tell)
                        }
                    };

                    if let Some(error) = failed {
                        tracing::warn!("a setting was not saved: {error}");

                        if tell {
                            let error = error.to_string();
                            let cause = [("cause", i18n::Arg::from(&error))];
                            let text = i18n::text_with(&window, "settings-not-saved", &cause);
                            tell_window(&window, text);
                        }
                    }
                }
            });

        let worker = worker
            .inspect_err(|error| tracing::warn!("no thread to save the settings: {error}"))
            .ok();

        Self {
            jobs: Some(jobs),
            worker,
            ctx,
            loss_told: AtomicBool::new(false),
        }
    }

    fn send(&self, job: Job) {
        let sent = self
            .jobs
            .as_ref()
            .is_some_and(|jobs| jobs.send(job).is_ok());

        if !sent {
            tracing::warn!("a setting was not saved: the settings thread is gone");

            if !self.loss_told.swap(true, Ordering::Relaxed) {
                tell_window(&self.ctx, i18n::text(&self.ctx, "settings-thread-gone"));
            }
        }
    }
}

impl SettingsStore for FileStore {
    fn save(&self, change: SettingChange) {
        self.send(Job::Save(change));
    }

    fn set_autostart(&self, on: bool) {
        self.send(Job::Autostart(on));
    }

    fn keep_state(&self, state: WindowState) {
        self.send(Job::State(state));
    }
}

/// The closed channel ends the thread's loop once the queued writes are
/// done.
impl Drop for FileStore {
    fn drop(&mut self) {
        drop(self.jobs.take());
        if let Some(worker) = self.worker.take()
            && worker.join().is_err()
        {
            tracing::warn!("the settings thread ended in a panic");
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct SettingsView<'a> {
    pub settings: &'a Settings,
    pub autostart: bool,
    /// The compositor blurs behind the window. Without it the blur setting
    /// has no effect.
    pub desktop_blur: bool,
    pub theme: ThemeChoice,
    pub motion: MotionChoice,
    /// The desktop's palettes, which System keeps.
    pub desktop: Palettes,
}

fn tell_window(ctx: &Context, text: Cow<'static, str>) {
    raise(ctx, toasts::Kind::Error, text);
    ctx.request_repaint();
}
