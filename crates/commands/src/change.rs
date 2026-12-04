//! The plans behind the changing commands: the same queue domains, page
//! rules and planner the window uses, without the window. No I/O.

mod service;
#[cfg(test)]
mod tests;
pub mod why;

use toolbox_catalog::ToggleCatalog;
use toolbox_cli::Exit;
use toolbox_cli::confirm::{Interrupted, Signal};
use toolbox_core::features::discover::Apps;
use toolbox_core::features::kernels::{self, Kernel, Listed, lacks_headers, running};
use toolbox_core::features::maintenance::page::{asks_first, run_now_plan};
use toolbox_core::features::{Refused as CoreRefused, toggles};
use toolbox_core::{ChangeSet, plan};
use toolbox_plan::{EntryId, PackageName, Plan, Toggle, Upgrader};
use toolbox_state::Snapshot;
use toolbox_state::kernels::RunningKernel;

pub use self::service::{UnitLookup, service, service_onto};

/// What a read of pacman's databases that failed is called on the command
/// line, with `not available:` in front as [`crate::out::unavailable`] adds it.
pub const DATABASES_UNREAD: &str = "pacman's databases could not be read";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refused {
    Unknown(String),
    /// The page would refuse the same click.
    Rule(String),
    NothingToDo(String),
    Unavailable(String),
    /// Ctrl+C or another signal at a question. The terminal already
    /// showed it, so nothing is printed.
    Interrupted(Signal),
}

impl From<Interrupted> for Refused {
    fn from(Interrupted(signal): Interrupted) -> Self {
        Self::Interrupted(signal)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KernelChange {
    Install,
    Remove,
    Headers,
}

impl Refused {
    /// The change needs pacman's databases, which could not be read.
    pub(crate) fn databases_unread() -> Self {
        Self::Unavailable(format!("not available: {DATABASES_UNREAD}"))
    }

    pub const fn exit(&self) -> Exit {
        match self {
            Self::Unknown(_) | Self::Unavailable(_) => Exit::Unavailable,
            Self::Rule(_) => Exit::PageRule,
            Self::NothingToDo(_) => Exit::Success,
            Self::Interrupted(signal) => signal.exit(),
        }
    }

    pub fn line(&self, paint: toolbox_cli::output::Paint) -> String {
        match self {
            Self::Interrupted(_) => String::new(),
            Self::NothingToDo(message) => message.clone(),
            Self::Unknown(message) | Self::Rule(message) | Self::Unavailable(message) => {
                match message.split_once('\n') {
                    Some((error, hint)) => format!("{}\n{}", paint.error(error), paint.hint(hint)),
                    None => paint.error(message),
                }
            }
        }
    }

    #[must_use = "returns the new value, the old one stays as it was"]
    pub(crate) fn hinted<'a>(self, wanted: &str, known: impl IntoIterator<Item = &'a str>) -> Self {
        let Some(hint) = toolbox_cli::suggest::did_you_mean(wanted, known) else {
            return self;
        };

        match self {
            Self::Unknown(message) => Self::Unknown(format!("{message}\n{hint}")),
            Self::Rule(message) => Self::Rule(format!("{message}\n{hint}")),
            other @ (Self::NothingToDo(_) | Self::Unavailable(_) | Self::Interrupted(_)) => other,
        }
    }

    pub(super) fn page_rule(why: impl Into<String>) -> Self {
        Self::Rule(why.into())
    }

    pub fn message(&self) -> &str {
        match self {
            Self::Unknown(message)
            | Self::Rule(message)
            | Self::NothingToDo(message)
            | Self::Unavailable(message) => message,
            Self::Interrupted(_) => "",
        }
    }
}

/// A switch of one of `catalogs` on or off, with what it needs and what
/// conflicts with it, as a click on the page would queue it.
///
/// # Errors
///
/// [`Refused`] for an unknown id or a click the page would refuse.
pub fn toggle(
    catalogs: &[&ToggleCatalog],
    id: &str,
    want: Toggle,
    snapshot: &Snapshot,
) -> Result<Plan, Refused> {
    fresh(|changes| toggle_onto(catalogs, id, want, snapshot, changes))
}

/// [`toggle`] onto `changes`, as the page queues it onto its queue.
///
/// # Errors
///
/// [`Refused`] for an unknown id or a click the page would refuse.
pub fn toggle_onto(
    catalogs: &[&ToggleCatalog],
    id: &str,
    want: Toggle,
    snapshot: &Snapshot,
    changes: &mut ChangeSet,
) -> Result<(), Refused> {
    let (catalog, entry) = EntryId::new(id)
        .ok()
        .and_then(|wanted| {
            catalogs
                .iter()
                .find_map(|catalog| catalog.entry(&wanted).map(|entry| (catalog, entry)))
        })
        .ok_or_else(|| {
            Refused::Unknown(format!("no switch is called `{id}`, see `toggle list`")).hinted(
                id,
                catalogs
                    .iter()
                    .flat_map(|catalog| catalog.entries().map(|entry| entry.id().as_str())),
            )
        })?;

    toggles::toggle(catalog, entry.id(), want, snapshot, changes)
        .map_err(|refused| toggle_refused(&refused))
}

pub fn toggle_refused(refused: &CoreRefused<toggles::Refusal, toggles::Subject>) -> Refused {
    let name = refused.subject.as_str();

    match refused.refusal {
        toggles::Refusal::Kernel(kept) => crate::packages::kept_package(name, kept.into(), None),
        // Of a dependency the subject is that dependency, which stays.
        toggles::Refusal::Protected(why) | toggles::Refusal::TakesAlong(why) => {
            crate::packages::kept_package(
                name,
                toolbox_core::features::packages::queue::Refusal::Protected(why),
                None,
            )
        }
        toggles::Refusal::Unknown => Refused::page_rule(why::switch_unknown()),
        toggles::Refusal::Unmet => Refused::page_rule(why::switch_unmet()),
        toggles::Refusal::Account(refusal) => Refused::page_rule(why::membership(refusal, name)),
    }
}

/// # Errors
///
/// [`Refused::Unknown`] for an id the catalog lacks.
pub fn app(apps: &Apps, id: &str, want: Toggle, snapshot: &Snapshot) -> Result<Plan, Refused> {
    fresh(|changes| app_onto(apps, id, want, snapshot, changes))
}

/// # Errors
///
/// [`Refused::Unknown`] for an id the catalog lacks.
pub fn app_onto(
    apps: &Apps,
    id: &str,
    want: Toggle,
    snapshot: &Snapshot,
    changes: &mut ChangeSet,
) -> Result<(), Refused> {
    let unknown = || {
        Refused::Unknown(format!("the catalog has no app `{id}`, see `apps list`"))
            .hinted(id, apps.all().map(|hit| hit.entry.id().as_str()))
    };

    let entry = EntryId::new(id).map_err(|_invalid| unknown())?;
    apps.toggle(&entry, want, snapshot, changes)
        .map_err(|refused| match refused.refusal {
            toggles::Refusal::Unknown => unknown(),
            toggles::Refusal::Unmet
            | toggles::Refusal::Account(_)
            | toggles::Refusal::Kernel(_)
            | toggles::Refusal::Protected(_)
            | toggles::Refusal::TakesAlong(_) => toggle_refused(&refused),
        })
}

/// A kernel installed or removed, or its headers installed. The kernel
/// that runs and the last one stay.
///
/// # Errors
///
/// [`Refused`] for a package that is no kernel, a removal the Kernels
/// page refuses, or headers of a kernel that is not installed.
pub fn kernel(
    kernels: &[Kernel],
    name: &PackageName,
    change: KernelChange,
    snapshot: &Snapshot,
) -> Result<Plan, Refused> {
    fresh(|changes| kernel_onto(kernels, name, change, snapshot, changes))
}

/// [`kernel`] onto `changes`, where a queued install counts as installed.
///
/// # Errors
///
/// As [`kernel`].
pub fn kernel_onto(
    kernels: &[Kernel],
    name: &PackageName,
    change: KernelChange,
    snapshot: &Snapshot,
    changes: &mut ChangeSet,
) -> Result<(), Refused> {
    let kernel = kernels
        .iter()
        .find(|kernel| kernel.name == *name)
        .ok_or_else(|| {
            Refused::Unknown(format!("`{name}` is no kernel, see `kernels list`")).hinted(
                name.as_str(),
                kernels.iter().map(|kernel| kernel.name.as_str()),
            )
        })?;

    let listed = Listed {
        kernels,
        running: snapshot
            .part::<RunningKernel>()
            .and_then(|booted| running(booted, kernels)),
    };

    match change {
        // The page's own click: the kernel with its headers.
        KernelChange::Install | KernelChange::Remove => {
            let wish = Toggle::from_on(change == KernelChange::Install);
            kernels::toggle(kernel, wish, listed, changes, snapshot).map_err(|refused| {
                let along = refused.subject.as_str();
                crate::packages::kept_package(name.as_str(), refused.refusal.into(), Some(along))
            })?;
        }
        KernelChange::Headers if kernel.installed.is_none() => {
            return Err(Refused::Rule(format!("{name} is not installed")));
        }
        KernelChange::Headers if !lacks_headers(kernel, changes) => {
            return Err(Refused::NothingToDo(format!(
                "Nothing to do: the headers of {name} are installed."
            )));
        }
        KernelChange::Headers => {
            kernels::set_headers(kernel, Toggle::On, changes, snapshot);
        }
    }

    Ok(())
}

/// The name to type for a task that reinstalls or wipes.
///
/// # Errors
///
/// [`Refused::Unknown`] for an id the page has no Run button for.
pub fn task(id: &str, upgrader: Upgrader) -> Result<(Plan, Option<String>), Refused> {
    let plan = run_now_plan(id, upgrader).ok_or_else(|| {
        Refused::Unknown(format!("no task is called `{id}`, see `maintenance list`"))
            .hinted(id, super::names::task_ids().iter().map(String::as_str))
    })?;

    Ok((plan, asks_first(id).then(|| id.to_owned())))
}

/// # Errors
///
/// [`Refused::Rule`] with the line `why` gives for what `edit` refused.
pub fn page_edit<E, W>(
    changes: &mut ChangeSet,
    snapshot: &Snapshot,
    why: impl FnOnce(E) -> W,
    edit: impl FnOnce(&mut ChangeSet, &Snapshot) -> Result<(), E>,
) -> Result<(), Refused>
where
    W: Into<String>,
{
    edit(changes, snapshot).map_err(|refusal| Refused::page_rule(why(refusal)))
}

/// The plan of a change built onto an empty queue, for a command that
/// carries it out now.
///
/// # Errors
///
/// What `build` refused.
pub fn fresh(build: impl FnOnce(&mut ChangeSet) -> Result<(), Refused>) -> Result<Plan, Refused> {
    let mut changes = ChangeSet::default();
    build(&mut changes)?;

    Ok(plan(&changes))
}
