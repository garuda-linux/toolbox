//! Which change commands `queue add` takes, and their wishes built onto
//! the queue by the same functions the commands use. What the window runs
//! at once (a start of a service, a password, an update) never waits in
//! its queue, so it does not wait here either.

#[cfg(test)]
mod tests;

use core::slice;

use toolbox_cli::args::{
    AppsCommand, BootCommand, BootSet, Command, DkmsBuild, DkmsCommand, DriversCommand, EditUser,
    EntryArgs, Group, GroupArgs, GroupsCommand, KernelArgs, KernelsCommand, LocaleArgs,
    LocalesCommand, MaintenanceCommand, MergeResolveArgs, MergesCommand, ModuleArgs,
    NetworkCommand, PackageArgs, PackageInstall, PackagesCommand, ParamAdd, ParamArgs,
    ParamCommand, RemoveUser, ServicesAction, ServicesRead, ToggleCommand, TweaksCommand, UnitArgs,
    UnitChange, UserArgs, UsersCommand,
};
use toolbox_cli::confirm::Typed;
use toolbox_core::ChangeSet;
use toolbox_core::features::maintenance::{Operation, RunTask};
use toolbox_plan::{Toggle, UnitScope};
use toolbox_services::catalogs::Catalogs;
use toolbox_state::Snapshot;
use toolbox_state::parts::{EnabledUnits, EnabledUserUnits};

use crate::accounts;
use crate::act::toggle_pages;
use crate::change::{KernelChange, session_unit, staying};

#[derive(Debug)]
pub(super) enum Queueable<'a> {
    Toggle(&'a EntryArgs, Toggle),
    App(&'a EntryArgs, Toggle),
    Unit(UnitChange, &'a UnitArgs),
    Kernel(&'a KernelArgs, KernelChange),
    Package(&'a PackageArgs, Toggle),
    /// Repository installs, or AUR builds with `--aur`.
    Install(&'a PackageInstall),
    Task(Operation),
    Dkms(&'a DkmsBuild),
    Locale(&'a LocaleArgs, Toggle),
    SystemLocale(&'a LocaleArgs),
    EditUser(&'a EditUser),
    Lock(&'a UserArgs, Toggle),
    RemoveUser(&'a RemoveUser),
    Group(&'a GroupArgs, Toggle),
    BootSet(&'a BootSet),
    AddParameter(&'a ParamAdd),
    RemoveParameter(&'a ParamArgs),
    Driver(&'a ModuleArgs, Toggle),
    Tweak(&'a TweaksCommand),
    Merge(&'a MergeResolveArgs),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotQueued {
    /// The window runs it at once, beside the queue.
    AtOnce,
    /// It changes nothing.
    Reads,
    /// `--yes`, `--dry-run` and `--json` belong to `queue apply`.
    Flag,
}

impl Queueable<'_> {
    /// The name to type before the change joins the queue, for one that
    /// wipes a home or stops what the session lives on, as the command
    /// that runs it now asks. Disabling a unit that is not enabled in
    /// `system` at most takes a queued enable back and stops nothing.
    pub fn typed(&self, system: &Snapshot) -> Option<Typed> {
        match self {
            Self::Unit(UnitChange::Disable, args) if !may_be_enabled(args, system) => None,
            Self::Unit(change, args) => session_unit(*change, &args.unit),
            Self::RemoveUser(args) if args.delete_home => {
                Some(Typed::removal(args.user.to_string()))
            }
            Self::Toggle(..)
            | Self::App(..)
            | Self::Kernel(..)
            | Self::Package(..)
            | Self::Install(_)
            | Self::Task(_)
            | Self::Dkms(_)
            | Self::Locale(..)
            | Self::SystemLocale(_)
            | Self::EditUser(_)
            | Self::Lock(..)
            | Self::RemoveUser(_)
            | Self::Group(..)
            | Self::BootSet(_)
            | Self::AddParameter(_)
            | Self::RemoveParameter(_)
            | Self::Driver(..)
            | Self::Tweak(_)
            | Self::Merge(_) => None,
        }
    }

    /// Whether a repository that could not be read may hold what it names.
    pub const fn names_packages(&self) -> bool {
        matches!(self, Self::App(..) | Self::Package(..) | Self::Install(_))
    }

    /// The notes on the packages the change leaves out as they are as
    /// asked already, as `packages install` and `packages remove` give, and
    /// the one on a home folder that is missing.
    /// `queued` is the queue before the change.
    pub fn left_out(&self, system: &Snapshot, queued: &ChangeSet) -> Vec<String> {
        let (packages, want) = match self {
            Self::Package(args, want) => (&args.packages, *want),
            Self::Install(args) => (&args.packages, Toggle::On),
            Self::EditUser(args) => return accounts::home_note(args).into_iter().collect(),
            Self::Toggle(..)
            | Self::App(..)
            | Self::Unit(..)
            | Self::Kernel(..)
            | Self::Task(_)
            | Self::Dkms(_)
            | Self::Locale(..)
            | Self::SystemLocale(_)
            | Self::Lock(..)
            | Self::RemoveUser(_)
            | Self::Group(..)
            | Self::BootSet(_)
            | Self::AddParameter(_)
            | Self::RemoveParameter(_)
            | Self::Driver(..)
            | Self::Tweak(_)
            | Self::Merge(_) => return Vec::new(),
        };

        crate::packages::left_out(packages, want, system, queued)
    }

    pub fn rivals_staying(
        &self,
        catalogs: &Catalogs,
        system: &Snapshot,
        queued: &ChangeSet,
    ) -> Vec<String> {
        let Self::Toggle(args, want) = self else {
            return Vec::new();
        };

        let pages = toggle_pages(catalogs);
        staying(&pages, slice::from_ref(&args.id), *want, system, queued)
    }
}

impl NotQueued {
    pub const fn words(self) -> (&'static str, &'static str) {
        match self {
            Self::AtOnce => (
                "this change runs at once, it never waits in the queue",
                "run it without `queue add`",
            ),
            Self::Reads => (
                "this command cannot be queued, the queue holds changes to the system alone",
                "garuda-toolbox queue add apps install firefox",
            ),
            Self::Flag => (
                "--yes, --dry-run and --json belong to `queue apply`",
                "queue the change without them",
            ),
        }
    }
}
/// What `command` would queue.
///
/// # Errors
///
/// [`NotQueued`] for a command the window runs at once, one that only
/// reads, or one with the flags of a change run now.
#[expect(
    clippy::too_many_lines,
    reason = "one arm per change command, a new command fails to compile until it is sorted in"
)]
pub(super) fn queueable(command: &Command) -> Result<Queueable<'_>, NotQueued> {
    let confirm = command.confirm().ok_or(NotQueued::Reads)?;
    if confirm.yes || confirm.dry_run || confirm.json {
        return Err(NotQueued::Flag);
    }

    match command {
        Command::Toggle(ToggleCommand::On(args)) => Ok(Queueable::Toggle(args, Toggle::On)),
        Command::Toggle(ToggleCommand::Off(args)) => Ok(Queueable::Toggle(args, Toggle::Off)),
        Command::Apps(AppsCommand::Install(args)) => Ok(Queueable::App(args, Toggle::On)),
        Command::Apps(AppsCommand::Remove(args)) => Ok(Queueable::App(args, Toggle::Off)),
        Command::Packages(PackagesCommand::Install(args)) => Ok(Queueable::Install(args)),
        Command::Packages(PackagesCommand::Remove(args)) => {
            Ok(Queueable::Package(args, Toggle::Off))
        }
        Command::Services(services) => match services.action() {
            ServicesAction::Change(
                change @ (UnitChange::Enable
                | UnitChange::Disable
                | UnitChange::Mask
                | UnitChange::Unmask),
                args,
            ) => Ok(Queueable::Unit(change, args)),
            ServicesAction::Change(
                UnitChange::Start | UnitChange::Stop | UnitChange::Restart | UnitChange::Reload,
                _,
            )
            | ServicesAction::Read(ServicesRead::List(_) | ServicesRead::Show(_)) => {
                Err(NotQueued::AtOnce)
            }
        },
        Command::Kernels(KernelsCommand::Install(args)) => {
            Ok(Queueable::Kernel(args, KernelChange::Install))
        }
        Command::Kernels(KernelsCommand::Remove(args)) => {
            Ok(Queueable::Kernel(args, KernelChange::Remove))
        }
        Command::Kernels(KernelsCommand::Headers(args)) => {
            Ok(Queueable::Kernel(args, KernelChange::Headers))
        }
        Command::Maintenance(MaintenanceCommand::Run(args))
            if let Some(RunTask::Operation(operation)) = RunTask::from_key(args.task.as_str()) =>
        {
            Ok(Queueable::Task(operation))
        }
        Command::Dkms(DkmsCommand::Build(args)) => Ok(Queueable::Dkms(args)),
        Command::Locales(LocalesCommand::Enable(args)) => Ok(Queueable::Locale(args, Toggle::On)),
        Command::Locales(LocalesCommand::Disable(args)) => Ok(Queueable::Locale(args, Toggle::Off)),
        Command::Locales(LocalesCommand::System(args)) => Ok(Queueable::SystemLocale(args)),
        Command::Users(UsersCommand::Edit(args)) => Ok(Queueable::EditUser(args)),
        Command::Users(UsersCommand::Lock(args)) => Ok(Queueable::Lock(args, Toggle::On)),
        Command::Users(UsersCommand::Unlock(args)) => Ok(Queueable::Lock(args, Toggle::Off)),
        Command::Users(UsersCommand::Remove(args)) => Ok(Queueable::RemoveUser(args)),
        Command::Groups(GroupsCommand::Add(args)) => Ok(Queueable::Group(args, Toggle::On)),
        Command::Groups(GroupsCommand::Remove(args)) => Ok(Queueable::Group(args, Toggle::Off)),
        Command::Boot(Group(BootCommand::Set(args))) => Ok(Queueable::BootSet(args)),
        Command::Boot(Group(BootCommand::Param(ParamCommand::Add(args)))) => {
            Ok(Queueable::AddParameter(args))
        }
        Command::Boot(Group(BootCommand::Param(ParamCommand::Remove(args)))) => {
            Ok(Queueable::RemoveParameter(args))
        }
        Command::Network(Group(NetworkCommand::Drivers(DriversCommand::Blacklist(args)))) => {
            Ok(Queueable::Driver(args, Toggle::On))
        }
        Command::Network(Group(NetworkCommand::Drivers(DriversCommand::Allow(args)))) => {
            Ok(Queueable::Driver(args, Toggle::Off))
        }
        Command::Tweaks(Group(
            tweak @ (TweaksCommand::Dns(_)
            | TweaksCommand::WifiBackend(_)
            | TweaksCommand::Hblock(_)
            | TweaksCommand::UpdateFlag(_)),
        )) => Ok(Queueable::Tweak(tweak)),
        Command::Merges(MergesCommand::Resolve(args)) => Ok(Queueable::Merge(args)),
        Command::Status(_)
        | Command::Doctor(_)
        | Command::Pages(_)
        | Command::Guide(_)
        | Command::Diagnostics(_)
        | Command::Toggle(_)
        | Command::Apps(_)
        | Command::Packages(_)
        | Command::Kernels(_)
        | Command::Maintenance(_)
        | Command::Dkms(_)
        | Command::Locales(_)
        | Command::Users(_)
        | Command::Groups(_)
        | Command::Boot(_)
        | Command::Configs(_)
        | Command::Merges(_)
        | Command::Network(_)
        | Command::Tweaks(_)
        | Command::BootRepair(_)
        | Command::Setup(_)
        | Command::Settings(_)
        | Command::Update(_)
        | Command::Queue(_)
        | Command::Completions(_)
        | Command::Help(_) => Err(NotQueued::AtOnce),
    }
}

/// Unless the enabled units were read and it is not among them.
fn may_be_enabled(args: &UnitArgs, system: &Snapshot) -> bool {
    let enabled = match UnitScope::from_user(args.user) {
        UnitScope::System => system.part::<EnabledUnits>().map(|units| &units.0),
        UnitScope::User => system.part::<EnabledUserUnits>().map(|units| &units.0),
    };

    enabled.is_none_or(|enabled| enabled.contains(&args.unit))
}
