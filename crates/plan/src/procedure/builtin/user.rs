//! The builtins of the app.

use std::fmt;

use super::Builtin;
use crate::aur::REVIEW_TAIL;
use crate::config_file::UNCHANGED_WHY;
use crate::procedure::Shown;
use crate::{
    AUR_BUILT, AUR_CLONE, BuildRun, HomeWrite, MAKEPKG_ARGS, PackageName, TargetList, Toggle,
    UserConfigEdit,
};

/// The builtins that run in the app, as the user and never as root.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UserBuiltin {
    /// Turns one edit of a config file in the user's home on or off.
    EditUserConfig { edit: UserConfigEdit, on: Toggle },
    /// [`super::RootBuiltin::WriteConfigFile`] for a file in the user's home.
    WriteHomeFile(HomeWrite),
    /// `makepkg` without `-s` in the app's clone of `base`, with `PKGDEST` at
    /// the run's folder.
    BuildAur { base: PackageName, run: BuildRun },
    /// `paru -G` of every base into the app's clone folder, then the
    /// changes to each build file, and one question before anything is
    /// built.
    ReviewAur { bases: TargetList<PackageName> },
}

impl Builtin for UserBuiltin {
    fn write_command(&self, out: &mut fmt::Formatter<'_>, _shown: Shown) -> fmt::Result {
        match self {
            Self::EditUserConfig { edit, on } => out.write_str(&edit.describe(*on)),
            Self::WriteHomeFile(write) => out.write_str(&write.command()),
            Self::BuildAur { base, run } => {
                write!(
                    out,
                    "PKGDEST=~/{AUR_BUILT}/{run} makepkg {}, in ~/{AUR_CLONE}/{base}",
                    MAKEPKG_ARGS.join(" "),
                )
            }
            Self::ReviewAur { bases } => {
                let names: Vec<&str> = bases.iter().map(PackageName::as_str).collect();

                write!(
                    out,
                    "paru -G -- {} in ~/{AUR_CLONE}{REVIEW_TAIL}",
                    names.join(" "),
                )
            }
        }
    }

    fn why(&self) -> Option<&'static str> {
        match self {
            Self::WriteHomeFile(_) => Some(UNCHANGED_WHY),
            Self::EditUserConfig { edit: _, on: _ }
            | Self::BuildAur { base: _, run: _ }
            | Self::ReviewAur { bases: _ } => None,
        }
    }
}
