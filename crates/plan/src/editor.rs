//! The terminal editors the Config Files page may start, and the private
//! copy they edit. `$VISUAL` and `$EDITOR` are command lines in other
//! programs. Here they only pick one of a closed list, so nothing from the
//! environment is ever run.

#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};
use strum::VariantArray as _;

use crate::component::{InvalidPathShapeError, PathShape, check_parts};
use crate::procedure::{Command, Program};
use crate::shown::Shown;

/// The two folders every [`EditCopy`] lies in, below the user's runtime or
/// cache folder.
pub const EDIT_FOLDER: &str = "garuda-toolbox/edit";

/// Linux's `PATH_MAX`.
const MAX_PATH_BYTES: usize = 4096;

const SHAPE: PathShape = PathShape::new(MAX_PATH_BYTES);

/// Lets the Console's glass show behind vim and Neovim, whose colour schemes fill it.
const CLEAR_BACKGROUND: &str =
    "highlight Normal ctermbg=NONE guibg=NONE | highlight NonText ctermbg=NONE guibg=NONE";

/// A terminal editor that runs inside the Console.
#[derive(
    Clone,
    Copy,
    Debug,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    Serialize,
    Deserialize,
    strum::VariantArray,
)]
#[serde(rename_all = "kebab-case")]
pub enum Editor {
    Micro,
    Nano,
    Vim,
    Neovim,
    Vi,
    Helix,
    Emacs,
    Ne,
    Joe,
    Mcedit,
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum InvalidEditCopyError {
    #[error("the path of the copy {0}")]
    Shape(InvalidPathShapeError),
    #[error("the path of the copy `{}` is not absolute", Shown::new(.0))]
    Relative(String),
    #[error("the copy `{}` is not a file in the toolbox's edit folder", Shown::new(.0))]
    OutsideEditFolder(String),
}

impl From<InvalidPathShapeError> for InvalidEditCopyError {
    fn from(shape: InvalidPathShapeError) -> Self {
        Self::Shape(shape)
    }
}

impl Program {
    pub fn is_editor(self) -> bool {
        Editor::VARIANTS
            .iter()
            .any(|editor| editor.program() == self)
    }
}

/// The file an editor works on: `<base>/garuda-toolbox/edit/<id>/<name>`,
/// absolute and without `..`, in a folder of this one edit. Never the
/// config file itself, so no editor needs root.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EditCopy(String);

validated_string!(EditCopy, InvalidEditCopyError);

impl Editor {
    /// The fallbacks, in the order they are tried when `$VISUAL` and
    /// `$EDITOR` name none of the editors. micro is what Garuda ships.
    pub const FALLBACKS: [Self; 3] = [Self::Micro, Self::Nano, Self::Vi];

    /// The editor a `$VISUAL` or `$EDITOR` value asks for: the file name
    /// of its first word. Arguments and folders in the value are dropped,
    /// the editor always starts from its fixed path.
    pub fn from_variable(value: &str) -> Option<Self> {
        let word = value.split_whitespace().next()?;
        let name = word.rsplit('/').next()?;

        Self::VARIANTS
            .iter()
            .copied()
            .find(|editor| editor.names().contains(&name))
    }

    pub const fn names(self) -> &'static [&'static str] {
        match self {
            Self::Micro => &["micro"],
            Self::Nano => &["nano"],
            Self::Vim => &["vim"],
            Self::Neovim => &["nvim"],
            Self::Vi => &["vi"],
            Self::Helix => &["helix", "hx"],
            Self::Emacs => &["emacs"],
            Self::Ne => &["ne"],
            Self::Joe => &["joe"],
            Self::Mcedit => &["mcedit"],
        }
    }

    pub const fn program(self) -> Program {
        match self {
            Self::Micro => Program::Micro,
            Self::Nano => Program::Nano,
            Self::Vim => Program::Vim,
            Self::Neovim => Program::Neovim,
            Self::Vi => Program::Vi,
            Self::Helix => Program::Helix,
            Self::Emacs => Program::Emacs,
            Self::Ne => Program::Ne,
            Self::Joe => Program::Joe,
            Self::Mcedit => Program::Mcedit,
        }
    }

    /// The editor opened on `copy`. The path is absolute, so no editor can
    /// read it as an option.
    pub fn command(self, copy: &EditCopy) -> Command {
        let command = Command::new(self.program());

        match self {
            // Without it Emacs opens a window of its own outside the Console.
            Self::Emacs => command.arg("-nw"),
            // `simple` leaves the background unset, so the Console's glass
            // shows through. All users may read micro's backups, and the
            // copy may be of a file only root reads.
            Self::Micro => command.args(["-colorscheme", "simple", "-backup", "false"]),
            // Runs after the user's vimrc, so only the background goes.
            Self::Vim | Self::Neovim => command.args(["-c", CLEAR_BACKGROUND]),
            Self::Mcedit => command.args(["-S", "modarcon16-defbg"]),
            // ex-vi has no colours, the others keep the terminal's
            // background. Helix takes a theme only from a whole config file.
            Self::Nano | Self::Vi | Self::Helix | Self::Ne | Self::Joe => command,
        }
        .arg(copy.as_str())
    }
}

impl EditCopy {
    /// # Errors
    ///
    /// [`InvalidEditCopyError`] for a path that is empty, overlong, relative, has a
    /// [hidden](toolbox_text::is_hidden) character or an empty, `.` or `..`
    /// component, or is no file of a folder directly in
    /// `garuda-toolbox/edit`.
    pub fn new(value: impl Into<String>) -> Result<Self, InvalidEditCopyError> {
        let value = value.into();

        SHAPE.check_text(&value)?;

        if !value.starts_with('/') {
            return Err(InvalidEditCopyError::Relative(value));
        }

        let value = check_parts(value)?;
        let in_edit_folder = value
            .rsplit_once('/')
            .and_then(|(own, _)| own.rsplit_once('/'))
            .is_some_and(|(folder, _)| folder.ends_with(&format!("/{EDIT_FOLDER}")));

        if !in_edit_folder {
            return Err(InvalidEditCopyError::OutsideEditFolder(value));
        }

        Ok(Self(value))
    }

    /// The name of the file the copy is of.
    pub fn file_name(&self) -> &str {
        self.0.rsplit_once('/').map_or("", |(_, name)| name)
    }
}
