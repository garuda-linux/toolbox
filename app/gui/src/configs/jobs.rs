//! The blocking parts of the Config Files page, each on a blocking thread
//! of the runtime: listing the files, reading one, comparing the copy the
//! editor left. Every result wakes the frame.

mod problems;
#[cfg(test)]
mod tests;

use core::sync::atomic::{AtomicBool, Ordering};
use std::fmt;
use std::io::ErrorKind;
use std::sync::Arc;

use tokio::runtime::Handle;
use toolbox_catalog::{ConfigFileCatalog, LoadProblem};
use toolbox_core::features::configs::choose_editor;
use toolbox_core::features::configs::session::{
    Compared, EditedFile, Fetched, Problem, ProblemCode,
};
use toolbox_core::features::configs::viewing::Viewed;
use toolbox_plan::protocol::Mode;
use toolbox_plan::{
    ConfigEntryLocation, ConfigFilePath, ConfigText, EditCopy, Editor, InvalidConfigTextError,
    WritableConfigPath,
};
use toolbox_services::configs::specs;
use toolbox_state::configs::Listing;
use toolbox_system::{ConfigFileSource, EditFolder, EditFolderError, Editing};
use toolbox_text::OutsideText;

use self::problems::read_home;
pub(super) use self::problems::{problem_of, stopped};
use super::turns::{Turn, Turns};
use crate::lane::Lane;

pub struct ConfigsSetup {
    pub runtime: Handle,
    pub source: Arc<dyn ConfigFileSource>,
    /// A broken catalog only empties the page, with the reason.
    pub catalog: Result<ConfigFileCatalog, LoadProblem>,
    pub copies: EditFolder,
    pub editing: Arc<dyn Editing>,
    /// `$VISUAL` and `$EDITOR`, which only pick from the known editors.
    pub visual: Option<String>,
    pub editor: Option<String>,
    /// A dry run opens no app for a file of the user.
    pub mode: Mode,
}

pub enum Landed {
    Listed(Listing),
    Fetched(Result<Fetched, Problem>),
    Compared(Result<Compared, Problem>),
    Viewed(u64, Result<Viewed, Problem>),
}

/// Two reads of one kind: only the newer one lands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Kind {
    List,
    Fetch,
    View,
    Compared,
}

#[derive(Clone)]
struct Tools {
    source: Arc<dyn ConfigFileSource>,
    copies: EditFolder,
    editing: Arc<dyn Editing>,
    visual: Option<String>,
    editor: Option<String>,
    /// Set when the page's jobs end with the app, so a password dialog no
    /// longer holds a read.
    cancel: Arc<AtomicBool>,
}

pub struct Jobs {
    runtime: Handle,
    mode: Mode,
    tools: Tools,
    ctx: egui::Context,
    lane: Lane<Landed, Kind>,
    /// Every job on the folder of copies runs in the order it was asked.
    folder: Turns,
}

impl fmt::Debug for ConfigsSetup {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ConfigsSetup").finish_non_exhaustive()
    }
}

impl fmt::Debug for Jobs {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Jobs").finish_non_exhaustive()
    }
}

impl Drop for Jobs {
    fn drop(&mut self) {
        self.tools.cancel.store(true, Ordering::Relaxed);
    }
}

impl Jobs {
    pub fn new(
        setup: ConfigsSetup,
        ctx: egui::Context,
    ) -> (Self, Result<ConfigFileCatalog, LoadProblem>) {
        let jobs = Self {
            lane: Lane::new(setup.runtime.clone(), crate::waking::repaint(ctx.clone())),
            runtime: setup.runtime,
            mode: setup.mode,
            tools: Tools {
                source: setup.source,
                copies: setup.copies,
                editing: setup.editing,
                visual: setup.visual,
                editor: setup.editor,
                cancel: Arc::default(),
            },
            ctx,
            folder: Turns::default(),
        };

        // A copy left by a crash may hold what only root can read.
        jobs.quietly(Tools::clear);
        (jobs, setup.catalog)
    }

    pub fn landed(&self) -> Vec<Landed> {
        self.lane.landed()
    }

    pub(super) fn open_home(&self, target: &ConfigEntryLocation) -> bool {
        let ConfigEntryLocation::Home(path) = target else {
            return false;
        };

        let Some(file) = self.tools.source.home_file(path) else {
            return false;
        };

        if self.mode.is_dry_run() {
            tracing::info!("dry run, not opening {}", file.display());
        } else {
            crate::links::open_file(&self.ctx, &file);
        }

        true
    }

    pub fn list(&self, catalog: &ConfigFileCatalog) {
        let specs = specs(catalog);
        self.blocking(
            Kind::List,
            move |tools| Landed::Listed(tools.source.listing(&specs)),
            || Landed::Listed(Listing::default()),
        );
    }

    pub(super) fn fetch(&self, file: EditedFile) {
        let name = file.file_name().to_owned();

        let turn = self.folder.take();
        self.blocking(
            Kind::Fetch,
            move |tools| Landed::Fetched(tools.fetch(&file, &name, turn)),
            || Landed::Fetched(Err(stopped())),
        );
    }

    pub fn view(&self, number: u64, path: ConfigFilePath) {
        self.blocking(
            Kind::View,
            move |tools| {
                Landed::Viewed(
                    number,
                    tools.read(&path).map(|(path, content)| Viewed {
                        path,
                        content: OutsideText::keep_lines(content.as_str()),
                    }),
                )
            },
            move || Landed::Viewed(number, Err(stopped())),
        );
    }

    pub fn compare(&self, copy: EditCopy, original: ConfigText) {
        let mut turn = self.folder.take();
        let tools = self.tools.clone();
        let runtime = self.runtime.clone();
        let edit = copy.clone();

        self.blocking(
            Kind::Compared,
            move |tools| {
                turn.wait();
                Landed::Compared(tools.compare(&copy, original))
            },
            move || {
                let unread = Problem::new(ProblemCode::EditUnread, edit.as_str());
                drop(runtime.spawn_blocking(move || tools.keep(&edit)));
                Landed::Compared(Err(unread))
            },
        );
    }

    pub fn reread(&self, file: EditedFile, edited: ConfigText) {
        self.blocking(
            Kind::Compared,
            move |tools| {
                Landed::Compared(
                    tools
                        .read_edited(&file)
                        .map(|(_, content)| Compared::between(content, edited)),
                )
            },
            || Landed::Compared(Err(stopped())),
        );
    }

    /// Removes the copies of this run on this thread, for the end of the
    /// app, when no blocking thread may get its turn anymore. A read still
    /// running is cancelled first, so it makes no copy after them.
    pub(super) fn clear_copies(&self) {
        self.tools.cancel.store(true, Ordering::Relaxed);
        if let Err(error) = self.tools.copies.clear_at_end() {
            tracing::warn!("cannot remove the copies of this run: {error}");
        }
    }

    pub fn remove(&self, copy: EditCopy) {
        self.quietly(move |tools| {
            if let Err(error) = tools.copies.remove(&copy) {
                tracing::warn!("cannot remove the copy {copy}: {error}");
            }
        });
    }

    fn blocking<W, S>(&self, kind: Kind, work: W, stopped: S)
    where
        W: FnOnce(&Tools) -> Landed + Send + 'static,
        S: FnOnce() -> Landed + Send + 'static,
    {
        let tools = self.tools.clone();
        self.lane.blocking(
            kind,
            move || work(&tools),
            |landed| landed.unwrap_or_else(|_panicked| stopped()),
        );
    }

    fn quietly<W>(&self, work: W)
    where
        W: FnOnce(&Tools) + Send + 'static,
    {
        let tools = self.tools.clone();
        let mut turn = self.folder.take();
        drop(self.runtime.spawn_blocking(move || {
            turn.wait();
            work(&tools);
        }));
    }
}

impl Tools {
    /// Picks the editor first: without one there is no point in asking
    /// for a password.
    ///
    /// The read happens before the turn, since it may wait on a password
    /// dialog. A failed read still waits, as the next turn follows this
    /// one's end.
    fn fetch(&self, file: &EditedFile, name: &str, mut turn: Turn) -> Result<Fetched, Problem> {
        let read = self
            .editor()
            .and_then(|editor| Ok((editor, self.read_edited(file)?)));

        turn.wait();
        let (editor, (target, original)) = read?;
        let copy = self
            .copies
            .create(name, &original)
            .map_err(|error| Problem::caused_by(ProblemCode::CopyFailed, Arc::new(error)))?;

        tracing::info!(
            "editing a copy of {target} (asked for as {file}) with {}",
            editor.program().name()
        );

        Ok(Fetched {
            editor,
            copy,
            original,
            target,
        })
    }

    /// The text of `file` and the file the write goes to. A root-owned
    /// file may lead elsewhere through its links, the helper checks it
    /// again. A file of the user is read as the user and keeps its path.
    fn read_edited(&self, file: &EditedFile) -> Result<(EditedFile, ConfigText), Problem> {
        match file {
            EditedFile::Root(path) => {
                let (real, content) = self.read(path.path())?;
                let real = WritableConfigPath::try_from(real)
                    .map_err(|_read_only| Problem::of(ProblemCode::NotWritable))?;

                Ok((EditedFile::Root(real), content))
            }
            EditedFile::Home(path) => {
                let real = self
                    .source
                    .home_file(path)
                    .ok_or_else(|| Problem::of(ProblemCode::NoHome))?;

                read_home(&real).map(|content| (file.clone(), content))
            }
        }
    }

    /// Without the copy there is no edit to keep. Any other failure leaves
    /// one behind that the user may not have saved elsewhere.
    fn compare(&self, copy: &EditCopy, original: ConfigText) -> Result<Compared, Problem> {
        let read = self
            .editing
            .after_edit(&self.copies, copy)
            .and_then(|()| self.copies.read(copy));

        match read {
            Ok(Ok(edited)) => Ok(Compared::between(original, edited)),
            Ok(Err(InvalidConfigTextError::NotText)) => {
                Err(self.kept(ProblemCode::EditNotText, copy))
            }
            Ok(Err(InvalidConfigTextError::TooLarge { max: _ })) => {
                Err(self.kept(ProblemCode::EditTooLarge, copy))
            }
            Err(EditFolderError::Io(error)) if error.kind() == ErrorKind::NotFound => {
                Err(Problem::caused_by(ProblemCode::CopyFailed, error))
            }
            Err(error) => {
                tracing::warn!("cannot read the edited copy {copy}: {error}");
                Err(self.kept(ProblemCode::EditUnread, copy))
            }
        }
    }

    fn clear(&self) {
        if let Err(error) = self.copies.clear() {
            tracing::warn!("cannot empty the folder of copies: {error}");
        }
    }

    fn editor(&self) -> Result<Editor, Problem> {
        let chosen = choose_editor(self.visual.as_deref(), self.editor.as_deref(), |editor| {
            self.source.installed(editor)
        });

        self.editing
            .editor(chosen)
            .ok_or_else(|| Problem::of(ProblemCode::NoEditor))
    }

    fn read(&self, path: &ConfigFilePath) -> Result<(ConfigFilePath, ConfigText), Problem> {
        self.source
            .read(path, &self.cancel)
            .map(|read| (read.path, read.content))
            .map_err(problem_of)
    }

    fn kept(&self, code: ProblemCode, copy: &EditCopy) -> Problem {
        self.keep(copy);
        Problem::new(code, copy.as_str())
    }

    fn keep(&self, copy: &EditCopy) {
        if let Err(error) = self.copies.keep(copy) {
            tracing::warn!("the kept copy {copy} goes with the next start: {error}");
        }
    }
}
