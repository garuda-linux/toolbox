//! Which change commands `queue add` takes, and their wishes built onto
//! the queue by the same functions the commands use. What the window runs
//! at once (a start of a service, a password, an update) never waits in
//! its queue, so it does not wait here either.

#[cfg(test)]
mod tests;

use toolbox_cli::args::{
    AppsCommand, BootCommand, BootRepairCommand, BootSet, Command, ConfigsCommand, DkmsBuild,
    DkmsCommand, DriversCommand, EditUser, EntryArgs, Group, GroupArgs, GroupsCommand, KernelArgs,
    KernelsCommand, LocaleArgs, LocalesCommand, MaintenanceCommand, MergeResolveArgs,
    MergesCommand, ModuleArgs, NetworkCommand, PackArgs, PackageArgs, PackageInstall,
    PackagesCommand, PacksCommand, ParamAdd, ParamArgs, ParamCommand, QueueCommand, RemoveUser,
    ServicesAction, ServicesRead, SettingsCommand, SetupCommand, ToggleCommand, TweaksCommand,
    UnitArgs, UnitChange, UserArgs, UsersCommand,
};
use toolbox_cli::confirm::Typed;
use toolbox_core::features::maintenance::{Operation, RunTask};
use toolbox_plan::{Toggle, UnitScope};
use toolbox_state::Snapshot;
use toolbox_state::parts::{EnabledUnits, EnabledUserUnits};

use crate::change::{KernelChange, session_unit};

#[derive(Debug)]
pub enum Queueable<'a> {
    Toggle(&'a EntryArgs, Toggle),
    App(&'a EntryArgs, Toggle),
    Unit(UnitChange, &'a UnitArgs),
    Kernel(&'a KernelArgs, KernelChange),
    DefaultKernel(&'a KernelArgs),
    Package(&'a PackageArgs, Toggle),
    /// Repository installs, or AUR builds with `--aur`.
    Install(&'a PackageInstall),
    Task(Operation),
    Dkms(&'a DkmsBuild),
    Locale(&'a LocaleArgs, Toggle),
    SystemLocale(&'a LocaleArgs),
    Pack(&'a PackArgs, Toggle),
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
            | Self::DefaultKernel(_)
            | Self::Package(..)
            | Self::Install(_)
            | Self::Task(_)
            | Self::Dkms(_)
            | Self::Locale(..)
            | Self::SystemLocale(_)
            | Self::Pack(..)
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
        matches!(
            self,
            Self::App(..) | Self::Package(..) | Self::Install(_) | Self::Pack(..)
        )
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
    reason = "one arm per command, a new command or subcommand fails to compile until it is sorted in"
)]
pub fn queueable(command: &Command) -> Result<Queueable<'_>, NotQueued> {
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
        Command::Kernels(KernelsCommand::Default(args)) => Ok(Queueable::DefaultKernel(args)),
        Command::Maintenance(MaintenanceCommand::Run(args))
            if let Some(RunTask::Operation(operation)) = RunTask::from_key(args.task.as_str()) =>
        {
            Ok(Queueable::Task(operation))
        }
        Command::Dkms(DkmsCommand::Build(args)) => Ok(Queueable::Dkms(args)),
        Command::Locales(LocalesCommand::Enable(args)) => Ok(Queueable::Locale(args, Toggle::On)),
        Command::Locales(LocalesCommand::Disable(args)) => Ok(Queueable::Locale(args, Toggle::Off)),
        Command::Locales(LocalesCommand::System(args)) => Ok(Queueable::SystemLocale(args)),
        Command::Locales(LocalesCommand::Packs(PacksCommand::Install(args))) => {
            Ok(Queueable::Pack(args, Toggle::On))
        }
        Command::Locales(LocalesCommand::Packs(PacksCommand::Remove(args))) => {
            Ok(Queueable::Pack(args, Toggle::Off))
        }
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
        | Command::Toggle(ToggleCommand::List(_) | ToggleCommand::Show(_))
        | Command::Apps(AppsCommand::List(_))
        | Command::Packages(PackagesCommand::Search(_) | PackagesCommand::Show(_))
        | Command::Kernels(KernelsCommand::List(_))
        | Command::Maintenance(
            MaintenanceCommand::List(_) | MaintenanceCommand::Run(_) | MaintenanceCommand::Reset(_),
        )
        | Command::Dkms(DkmsCommand::List(_))
        | Command::Locales(
            LocalesCommand::List(_) | LocalesCommand::Packs(PacksCommand::List(_)),
        )
        | Command::Users(
            UsersCommand::List(_) | UsersCommand::Add(_) | UsersCommand::Password(_),
        )
        | Command::Groups(GroupsCommand::List(_))
        | Command::Boot(Group(BootCommand::Show(_) | BootCommand::Entries(_)))
        | Command::Configs(
            ConfigsCommand::List(_) | ConfigsCommand::Show(_) | ConfigsCommand::Edit(_),
        )
        | Command::Merges(MergesCommand::List(_) | MergesCommand::Show(_))
        | Command::Network(Group(
            NetworkCommand::Show(_)
            | NetworkCommand::Radio(_)
            | NetworkCommand::Drivers(
                DriversCommand::List(_) | DriversCommand::Load(_) | DriversCommand::Unload(_),
            )
            | NetworkCommand::PublicAddress(_)
            | NetworkCommand::Ping(_)
            | NetworkCommand::Traceroute(_),
        ))
        | Command::Tweaks(Group(TweaksCommand::List(_)))
        | Command::BootRepair(
            BootRepairCommand::Show(_)
            | BootRepairCommand::Regenerate(_)
            | BootRepairCommand::Reinstall(_),
        )
        | Command::Setup(SetupCommand::List(_) | SetupCommand::Apply(_))
        | Command::Settings(Group(
            SettingsCommand::List(_) | SettingsCommand::Get(_) | SettingsCommand::Set(_),
        ))
        | Command::Update(_)
        | Command::Queue(Group(
            QueueCommand::Show(_)
            | QueueCommand::Add(_)
            | QueueCommand::Remove(_)
            | QueueCommand::Clear(_)
            | QueueCommand::Apply(_),
        ))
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
