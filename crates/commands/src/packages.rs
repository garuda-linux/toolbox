//! The Packages page's commands: a search over the repository and the
//! installed packages or the AUR, one package shown, and an install or a
//! removal through the page's own rule.

pub mod aur;
mod kept;
mod needed;
mod rows;
#[cfg(test)]
mod tests;
mod wish;

use std::collections::{BTreeMap, BTreeSet};

pub use aur::{aur_info_text, aur_listing};
pub use kept::kept_package;
pub use needed::{none_needed, still_needed};
pub use rows::{PackageInfo, PackageRow, info_text, listing};
use tokio::runtime::Runtime;
use toolbox_aur::{AurError, AurSource, Cache};
use toolbox_cli::Exit;
use toolbox_cli::args::{PackageInstall, PackageShow, PackagesCommand, PackagesSearch};
use toolbox_config::Paths;
use toolbox_core::features::packages::list::{Catalog, Filter};
use toolbox_plan::{PackageName, Toggle};
use toolbox_state::Snapshot;
use toolbox_state::packages::{Installed, Origin};
use toolbox_state::parts::UnreadRepositories;
use toolbox_system::{
    Libalpm, PackageIndexSource, Paru, ProbeError, RouteSource as _, SystemRoute,
};
pub use wish::{
    GroupRead, InstallReads, change, change_onto, group_packages, group_shown, install,
    install_onto, left_out, no_group_removed, not_offered,
};

use super::act::run;
use super::change::{DATABASES_UNREAD, Refused};
use super::notes::Notes;
use super::out::{failure, print, print_one, warn};
use super::queue::{LiveReads, Queueable};
use super::{root, spinner, system, unavailable};
use crate::out::{Out, OutputSettings};

pub fn command(command: PackagesCommand, runtime: &Runtime, out: &mut Out<'_>) -> Exit {
    match command {
        PackagesCommand::Search(args) if args.aur => search_aur(&args, &aur_copy(), out),
        PackagesCommand::Search(args) => search(&args, &Libalpm::system(), out),
        PackagesCommand::Show(args) if args.aur => show_aur(&args, &aur_copy(), out),
        PackagesCommand::Show(args) => show(&args, &Libalpm::system(), &group_packages, out),
        PackagesCommand::Install(args) => install_command(&args, runtime, out),
        PackagesCommand::Remove(args) => {
            let system = system();
            warn_unread_of(out.settings(), &system);
            let packages = &args.packages;
            let queued = no_group_removed(packages, &group_packages, &system)
                .and_then(|()| change(&args, Toggle::Off, &system))
                .and_then(|queued| none_needed(packages, &system).map(|()| queued));

            let planned = Notes::new(&system, &LiveReads::of(runtime, out)).planned(
                &Queueable::Package(&args, Toggle::Off),
                queued,
                out.settings(),
            );

            run(planned, args.confirm, None, runtime, out)
        }
    }
}

fn install_command(args: &PackageInstall, runtime: &Runtime, out: &mut Out<'_>) -> Exit {
    let aur = aur_copy();
    let mut system = system();
    root::sudo_route(out.settings(), &mut system);
    warn_unread_of(out.settings(), &system);

    let queued = if args.aur {
        aur::queue_install(
            &args.packages,
            &aur,
            &system,
            &Paru::default(),
            SystemRoute::system().route(),
        )
    } else {
        let reads = InstallReads {
            aur: &aur,
            group: &group_packages,
        };

        install(args, reads, &system)
    };

    let planned = Notes::new(&system, &LiveReads::of(runtime, out)).planned(
        &Queueable::Install(args),
        queued,
        out.settings(),
    );

    run(planned, args.confirm, None, runtime, out)
}

/// The rows of the picked chip whose name or description holds the text,
/// and the repositories that are not searched.
///
/// # Errors
///
/// What the index read gave.
pub fn found(
    args: &PackagesSearch,
    source: &dyn PackageIndexSource,
) -> Result<(Vec<PackageRow>, UnreadRepositories), ProbeError> {
    let catalog = Catalog::new(source.index()?);
    let filter = if args.only.orphans {
        Filter::Orphans
    } else if args.only.optional {
        Filter::Optional
    } else if args.only.installed {
        Filter::Installed
    } else {
        Filter::All
    };

    let view = catalog.view(
        filter,
        args.text().unwrap_or_default(),
        &BTreeSet::default(),
    );

    let entries = catalog.entries();

    let rows = view
        .rows
        .iter()
        .filter_map(|&place| entries.get(place))
        .map(PackageRow::of)
        .collect();

    Ok((rows, catalog.unread().clone()))
}

fn search(args: &PackagesSearch, source: &dyn PackageIndexSource, out: &mut Out<'_>) -> Exit {
    match spinner::while_reading(out.spin(), || found(args, source)) {
        Ok((rows, unread)) => {
            warn_unread(out.settings(), &unread);
            print(args.read, &rows, out, listing)
        }
        Err(error) => unreadable(&error, out),
    }
}

fn show(
    args: &PackageShow,
    source: &dyn PackageIndexSource,
    group: GroupRead<'_>,
    out: &mut Out<'_>,
) -> Exit {
    let read = spinner::while_reading(out.spin(), || source.details(&args.package));

    let details = match read {
        Ok(Some(details)) => details,
        Ok(None) => {
            let members = spinner::while_reading(out.spin(), || group(&args.package));
            if !members.is_empty() {
                return group_shown(&args.package, &members).say(out);
            }

            let offered = match spinner::while_reading(out.spin(), || source.index()) {
                Ok(offered) => offered,
                Err(error) => return unreadable(&error, out),
            };

            warn_unread(out.settings(), &offered.unread);
            let databases = if offered.unread.0.is_empty() {
                "in no package database"
            } else {
                "in no package database that could be read"
            };

            let text = format!("`{}` is {databases}, see `packages search`", args.package);
            let names = offered.entries.iter().map(|entry| entry.name.as_str());

            return Refused::Unknown(text)
                .hinted(args.package.as_str(), names)
                .say(out);
        }
        Err(error) => return unreadable(&error, out),
    };

    if details.origin == Origin::Unread {
        let text = format!(
            "a repository that could not be read may offer `{}`, see `doctor`",
            args.package
        );

        warn(out.settings(), &text);
    }

    let info = PackageInfo::of(details);
    print_one(args.read, &info, out, info_text);

    Exit::Success
}

/// The AUR's copy in the cache folder, downloaded when a day old. The
/// `--aur` flag is the ask, so this runs whatever the window's setting.
pub fn aur_copy() -> Cache {
    Cache::system(Paths::from_process().aur_dir())
}

/// The installed packages of the local database. Without pacman nothing
/// is installed through it.
fn installed() -> Result<BTreeMap<PackageName, Installed>, ProbeError> {
    match Libalpm::system().installed_versions() {
        Ok(installed) => Ok(installed),
        Err(ProbeError::Unavailable) => Ok(BTreeMap::new()),
        Err(error) => Err(error),
    }
}

/// `read` with the installed packages, behind the spinner. `Err` is the
/// exit after the installed packages could not be read.
fn read_with_installed<T>(
    out: &mut Out<'_>,
    read: impl FnOnce(&BTreeMap<PackageName, Installed>) -> T,
) -> Result<T, Exit> {
    let installed = installed().map_err(|error| unreadable(&error, out))?;

    Ok(spinner::while_reading(out.spin(), || read(&installed)))
}

/// What a listing, a search or a change of packages lacks while the
/// database of a repository is missing or broken.
fn unread_note(unread: &UnreadRepositories) -> Option<String> {
    let names = unread.named()?;

    Some(format!(
        "the package database is missing or broken for: {names}. Their packages are left out. \
         `sudo pacman -Syyu` downloads it again"
    ))
}

pub fn warn_unread(settings: OutputSettings, unread: &UnreadRepositories) {
    if let Some(note) = unread_note(unread) {
        warn(settings, &note);
    }
}

/// [`warn_unread`] of the repositories `snapshot` was read without.
pub fn warn_unread_of(settings: OutputSettings, snapshot: &Snapshot) {
    if let Some(unread) = snapshot.part::<UnreadRepositories>() {
        warn_unread(settings, unread);
    }
}

fn search_aur(args: &PackagesSearch, aur: &dyn AurSource, out: &mut Out<'_>) -> Exit {
    let read = read_with_installed(out, |installed| aur::found(args.text(), aur, installed));

    match read {
        Ok(Ok(rows)) => print(args.read, &rows, out, aur_listing),
        Ok(Err(error)) => aur_unreadable(&error, out),
        Err(exit) => exit,
    }
}

fn show_aur(args: &PackageShow, aur: &dyn AurSource, out: &mut Out<'_>) -> Exit {
    let read = match read_with_installed(out, |installed| {
        aur::aur_info(&args.package, aur, installed)
    }) {
        Ok(read) => read,
        Err(exit) => return exit,
    };

    let info = match read {
        Ok(Some(info)) => info,
        Ok(None) => {
            super::out::say_error(
                out,
                &format!(
                    "`{}` is not in the AUR, see `packages search --aur`",
                    args.package
                ),
            );
            return Exit::Unavailable;
        }
        Err(error) => return aur_unreadable(&error, out),
    };

    print_one(args.read, &info, out, aur_info_text);

    Exit::Success
}

fn aur_unreadable(error: &AurError, out: &mut Out<'_>) -> Exit {
    let reason = match error {
        AurError::Waiting { next } => return unavailable(&aur::waiting_text(*next), out),
        AurError::Download(reason) => reason.to_string(),
        AurError::Storage { path, error: cause } => format!("{}: {cause}", path.display()),
    };

    failure(
        out,
        "the AUR's package list could not be read",
        Some(&reason),
    );
    Exit::Failure
}

fn unreadable(error: &ProbeError, out: &mut Out<'_>) -> Exit {
    match error.reason() {
        None => unavailable(DATABASES_UNREAD, out),
        Some(reason) => {
            failure(out, DATABASES_UNREAD, Some(&reason));
            Exit::Failure
        }
    }
}
