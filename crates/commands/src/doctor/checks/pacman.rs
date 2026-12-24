//! Whether pacman's configuration and databases can be read.

use super::{Check, Part, ok, problem};
use crate::doctor::facts::Pacman;

const PACMAN: Part = Part::new("pacman-databases", "pacman databases");

pub(super) fn check(pacman: &Pacman) -> Check {
    let config_fault = match pacman.configured {
        None => Some("cannot be read"),
        Some(0) => Some("names no repository"),
        Some(_) => None,
    };

    if let Some(fault) = config_fault {
        return problem(
            PACMAN,
            format!("/etc/pacman.conf {fault}: packages, kernels and apps show nothing"),
            "put your /etc/pacman.conf back, from a snapshot or from another system of the same edition"
                .to_owned(),
        );
    }

    if !pacman.local {
        return problem(
            PACMAN,
            "the local database cannot be read: packages, kernels and apps show nothing".to_owned(),
            "the toolbox needs pacman and /var/lib/pacman/local readable".to_owned(),
        );
    }

    if pacman.synced > 0 && !pacman.unread.is_empty() {
        return problem(
            PACMAN,
            format!(
                "missing or broken: {}. Their packages show nowhere",
                pacman.unread.join(", ")
            ),
            "download them again with a full update: sudo pacman -Syyu".to_owned(),
        );
    }

    match pacman.synced {
        0 => problem(
            PACMAN,
            "no repository database: updates and the app catalog cannot be read".to_owned(),
            "sync them with a full update: garuda-toolbox update".to_owned(),
        ),
        1 => ok(
            PACMAN,
            "readable, 1 repository: packages, kernels and apps".to_owned(),
        ),
        many => ok(
            PACMAN,
            format!("readable, {many} repositories: packages, kernels and apps"),
        ),
    }
}
