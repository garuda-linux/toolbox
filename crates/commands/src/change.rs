//! The plans behind the changing commands: the same queue domains, page
//! rules and planner the window uses, without the window. No I/O.

mod kernel;
mod rivals;
mod service;
#[cfg(test)]
mod tests;
pub mod why;

use toolbox_catalog::{Check, Requires, ToggleCatalog, ToggleEntry};
use toolbox_cli::Exit;
use toolbox_cli::confirm::{Interrupted, Signal, Typed};
use toolbox_core::features::discover::Apps;
use toolbox_core::features::maintenance::{Leftovers, Operation, RunTask};
use toolbox_core::features::{Refused as CoreRefused, toggles};
use toolbox_core::{ChangeSet, plan};
use toolbox_plan::{EntryId, Plan, Toggle};
use toolbox_services::i18n::{FALLBACK, text_in};
use toolbox_state::Snapshot;

pub use self::kernel::{kernel, kernel_onto, not_installed};
pub use self::rivals::staying;
pub use self::service::{
    FoundUnit, UnitLookup, dead_link, left_links, service, service_onto, session_unit, started,
};

/// What a read of pacman's databases that failed is called on the command
/// line, with `not available:` in front as [`crate::out::unavailable`] adds it.
pub const DATABASES_UNREAD: &str = "pacman's databases could not be read";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refused {
    Unknown(String),
    /// A value that cannot be parsed or is out of its range.
    Usage(String),
    /// The page would refuse the same click.
    Rule(String),
    NothingToDo(String),
    Unavailable(String),
    /// A file the change needs was not read. The exit is the one its
    /// `show` ends with.
    Unread(String, Exit),
    /// A question with no terminal to ask it on, as a change without
    /// `--yes` there.
    NoTerminal(String),
    /// Ctrl+C or another signal at a question. The terminal already
    /// showed it, so nothing is printed.
    Interrupted(Signal),
}

impl From<Interrupted> for Refused {
    fn from(Interrupted(signal): Interrupted) -> Self {
        Self::Interrupted(signal)
    }
}

/// The switches of the pages in a session of `desktops`.
#[derive(Clone, Copy, Debug)]
pub struct Switches<'a> {
    pub catalogs: &'a [&'a ToggleCatalog],
    pub desktops: &'a [String],
}

impl<'a> Switches<'a> {
    /// Without the entries that belong on another desktop.
    fn entries(self) -> impl Iterator<Item = (&'a ToggleCatalog, &'a ToggleEntry)> {
        self.catalogs
            .iter()
            .flat_map(|catalog| catalog.entries().map(move |entry| (*catalog, entry)))
            .filter(move |(_, entry)| entry.is_for_desktop(self.desktops))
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
        Self::unread(DATABASES_UNREAD)
    }

    /// In the words of [`crate::out::unavailable`].
    pub(crate) fn unread(what: &str) -> Self {
        Self::Unavailable(format!("not available: {what}"))
    }

    pub const fn exit(&self) -> Exit {
        match self {
            Self::Unknown(_) | Self::Unavailable(_) => Exit::Unavailable,
            Self::Unread(_, exit) => *exit,
            Self::Rule(_) => Exit::PageRule,
            Self::NoTerminal(_) => Exit::NeedsYes,
            Self::Usage(_) => Exit::Usage,
            Self::NothingToDo(_) => Exit::Success,
            Self::Interrupted(signal) => signal.exit(),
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
            other @ (Self::NothingToDo(_)
            | Self::Unavailable(_)
            | Self::Unread(_, _)
            | Self::NoTerminal(_)
            | Self::Usage(_)
            | Self::Interrupted(_)) => other,
        }
    }

    /// `Nothing to do: <reason>.`, as every command says it.
    pub fn nothing(reason: impl core::fmt::Display) -> Self {
        Self::NothingToDo(format!("Nothing to do: {reason}."))
    }

    pub(super) fn page_rule(why: impl Into<String>) -> Self {
        Self::Rule(why.into())
    }

    pub fn message(&self) -> &str {
        match self {
            Self::Unknown(message)
            | Self::Rule(message)
            | Self::NothingToDo(message)
            | Self::Unavailable(message)
            | Self::Unread(message, _)
            | Self::NoTerminal(message)
            | Self::Usage(message) => message,
            Self::Interrupted(_) => "",
        }
    }
}

/// A switch of `switches` on or off, with what it needs and what
/// conflicts with it, as a click on the page would queue it.
///
/// # Errors
///
/// [`Refused`] for an unknown id or a click the page would refuse.
pub fn toggle(
    switches: Switches<'_>,
    id: &str,
    want: Toggle,
    snapshot: &Snapshot,
) -> Result<ChangeSet, Refused> {
    let state: &str = want.into();
    fresh_queue(
        || format!("`{id}` is {state} already"),
        |changes| toggle_onto(switches, id, want, snapshot, changes),
    )
}

/// [`toggle`] onto `changes`, as the page queues it onto its queue.
///
/// # Errors
///
/// [`Refused`] for an unknown id or a click the page would refuse.
pub fn toggle_onto(
    switches: Switches<'_>,
    id: &str,
    want: Toggle,
    snapshot: &Snapshot,
    changes: &mut ChangeSet,
) -> Result<(), Refused> {
    let (catalog, entry) = switches
        .entries()
        .find(|(_, entry)| entry.id().as_str() == id)
        .ok_or_else(|| {
            Refused::Unknown(format!("no switch is called `{id}`, see `toggle list`"))
                .hinted(id, switches.entries().map(|(_, entry)| entry.id().as_str()))
        })?;

    if want.is_on() {
        offered(entry, snapshot, changes)?;
    }

    toggles::toggle(catalog, entry.id(), want, snapshot, changes).map_err(|refused| {
        toggle_refused(&refused, || {
            toggles::unmet(catalog, entry, snapshot, changes)
        })
    })?;

    Ok(())
}

/// The pages show no switch for an entry the system does not offer.
///
/// # Errors
///
/// The refusal of `packages install` for the entry's package.
pub fn offered(
    entry: &ToggleEntry,
    snapshot: &Snapshot,
    changes: &ChangeSet,
) -> Result<(), Refused> {
    if let Check::Package(package) = entry.check()
        && !toggles::is_offered(entry, snapshot, changes)
    {
        return Err(crate::packages::not_offered(package, snapshot));
    }

    Ok(())
}

/// `needs` names what an unmet switch waits for, asked only then.
pub fn toggle_refused(
    refused: &CoreRefused<toggles::Refusal, toggles::Subject>,
    needs: impl FnOnce() -> Requires,
) -> Refused {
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
        toggles::Refusal::Package(rule) => {
            crate::packages::kept_package("the package", rule, Some(name))
        }
        toggles::Refusal::Unknown => Refused::page_rule(why::switch_unknown()),
        toggles::Refusal::Unmet => Refused::page_rule(why::switch_unmet(&needs())),
        toggles::Refusal::Account(refusal) => Refused::page_rule(why::membership(refusal, name)),
    }
}

/// # Errors
///
/// As [`app_onto`].
pub fn app(apps: &Apps, id: &str, want: Toggle, snapshot: &Snapshot) -> Result<Plan, Refused> {
    fresh(
        || match want {
            Toggle::On => format!("`{id}` is installed already"),
            Toggle::Off => format!("`{id}` is not installed"),
        },
        |changes| app_onto(apps, id, want, snapshot, changes),
    )
}

/// # Errors
///
/// [`Refused::Unknown`] for an id the catalog lacks or an install of an
/// app no repository offers.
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
    let found = apps.all().find(|hit| *hit.entry.id() == entry);
    if let Some(hit) = found.filter(|_| want.is_on()) {
        offered(hit.entry, snapshot, changes)?;
    }

    apps.toggle(&entry, want, snapshot, changes)
        .map_err(|refused| match refused.refusal {
            toggles::Refusal::Unknown => unknown(),
            toggles::Refusal::Unmet
            | toggles::Refusal::Account(_)
            | toggles::Refusal::Kernel(_)
            | toggles::Refusal::Protected(_)
            | toggles::Refusal::TakesAlong(_)
            | toggles::Refusal::Package(_) => toggle_refused(&refused, || {
                found.map_or(Requires::Nothing, |hit| {
                    toggles::unmet(hit.catalog, hit.entry, snapshot, changes)
                })
            }),
        })
}

/// # Errors
///
/// [`Refused::Unknown`] for an id `maintenance list` does not print.
pub fn task(id: &str) -> Result<RunTask, Refused> {
    RunTask::from_key(id).ok_or_else(|| {
        Refused::Unknown(format!("no task is called `{id}`, see `maintenance list`"))
            .hinted(id, RunTask::all().map(RunTask::key))
    })
}

/// The name to type for a task that reinstalls or wipes, after the risk
/// the page's question names.
pub fn typed_task(task: RunTask) -> Option<Typed> {
    task.question_id().map(|question| Typed {
        name: task.key().to_owned(),
        risk: text_in(&FALLBACK, question),
    })
}

/// [`Refused::NothingToDo`] for `operation` on a system whose
/// leftovers `read` gives is known to give it nothing to do.
pub fn needless(operation: Operation, read: impl FnOnce() -> Leftovers) -> Option<Refused> {
    let reason = match operation {
        Operation::RemoveOrphans => "no package is an orphan",
        Operation::RemoveDatabaseLock => "pacman's database is not locked",
        Operation::RefreshKeyring | Operation::UpgradeSystem | Operation::CleanPackageCache => {
            return None;
        }
    };

    operation.needless(read()).then(|| Refused::nothing(reason))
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
/// What `build` refused, or [`Refused::NothingToDo`] with the reason
/// `nothing` gives when the system is as asked already.
pub fn fresh(
    nothing: impl FnOnce() -> String,
    build: impl FnOnce(&mut ChangeSet) -> Result<(), Refused>,
) -> Result<Plan, Refused> {
    fresh_queue(nothing, build).map(|queued| plan(&queued))
}

/// [`fresh`] as the queue its plan comes from, for a change with notes.
///
/// # Errors
///
/// As [`fresh`].
pub fn fresh_queue(
    nothing: impl FnOnce() -> String,
    build: impl FnOnce(&mut ChangeSet) -> Result<(), Refused>,
) -> Result<ChangeSet, Refused> {
    let mut changes = ChangeSet::default();
    build(&mut changes)?;

    if plan(&changes).is_empty() {
        return Err(Refused::nothing(nothing()));
    }

    Ok(changes)
}
