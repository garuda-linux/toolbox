//! Where a program of a step lies. A release runs the fixed Arch path and
//! nothing else. A development build on NixOS, which has no `/usr/bin`,
//! also looks in the system's profile and its setuid wrappers. Never in
//! the caller's `PATH`, which a root helper must not trust, except for a
//! terminal editor of a user step: it runs as the user, in the user's
//! Console, so the user's `PATH` grants it nothing the user lacks.

#[cfg(test)]
mod tests;

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use toolbox_plan::procedure::Program;
use toolbox_plan::{Editor, VariantArray as _};

use crate::Environment;

const NIXOS: [&str; 2] = ["/run/current-system/sw/bin", "/run/wrappers/bin"];

/// A development build may look further than a release for its tools and
/// data.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Build {
    Release,
    Development,
}

impl Build {
    /// A self-test release build is still a release here, so it hands root
    /// only to the program at the Arch place.
    pub const RUNNING: Self = if cfg!(debug_assertions) {
        Self::Development
    } else {
        Self::Release
    };
}

pub fn program(program: Program, environment: Environment) -> PathBuf {
    let path = std::env::var_os("PATH");
    lookup(
        program,
        environment,
        path.as_deref(),
        Build::RUNNING,
        Path::is_file,
    )
}

/// A root step gets the fixed path even for an editor, so the caller's
/// `PATH` never matters there, whatever `plan` puts in a root action.
pub fn lookup(
    program: Program,
    environment: Environment,
    path: Option<&OsStr>,
    build: Build,
    exists: impl Fn(&Path) -> bool,
) -> PathBuf {
    if environment == Environment::Inherited
        && Editor::VARIANTS
            .iter()
            .any(|editor| editor.program() == program)
        && let Some(found) = editor_path(program.path(), path, &exists)
    {
        return found;
    }

    self::path(program.path(), build, exists)
}

pub fn editor(program: Program) -> Option<PathBuf> {
    let path = std::env::var_os("PATH");
    editor_path(program.path(), path.as_deref(), Path::is_file)
}

fn editor_path(
    fixed: &str,
    path: Option<&OsStr>,
    exists: impl Fn(&Path) -> bool,
) -> Option<PathBuf> {
    let fixed = Path::new(fixed);
    if exists(fixed) {
        return Some(fixed.to_path_buf());
    }

    let name = fixed.file_name()?;
    std::env::split_paths(path?)
        .filter(|folder| folder.is_absolute())
        .map(|folder| folder.join(name))
        .find(|candidate| exists(candidate))
}

pub fn path(fixed: &str, build: Build, exists: impl Fn(&Path) -> bool) -> PathBuf {
    let fixed = Path::new(fixed);
    if build == Build::Release || exists(fixed) {
        return fixed.to_path_buf();
    }

    fixed
        .file_name()
        .and_then(|name| {
            NIXOS
                .iter()
                .map(|folder| Path::new(folder).join(name))
                .find(|candidate| exists(candidate))
        })
        .unwrap_or_else(|| fixed.to_path_buf())
}
