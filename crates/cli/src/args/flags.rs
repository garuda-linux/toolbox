//! Which of the two shared sets of flags each command takes. Every leaf of
//! the command tree is named, so a new command says whether it reads or
//! changes something before it compiles.

use super::{
    AppsCommand, BootCommand, BootRepairCommand, Command, ConfigsCommand, Confirm, DkmsCommand,
    DriversCommand, Group, GroupsCommand, GuideCommand, KernelsCommand, LocalesCommand,
    MaintenanceCommand, MergesCommand, NetworkCommand, PackagesCommand, PacksCommand, ParamAdd,
    ParamCommand, QueueCommand, Read, ReadList, ResetArgs, ResetList, ServicesCommand,
    SettingsCommand, SetupCommand, ToggleCommand, TweaksCommand, UsersCommand,
};

#[derive(Clone, Copy, Debug)]
pub enum Flags {
    /// It only reads and prints text or JSON.
    Read(Read),
    /// It asks before it changes something.
    Change(Confirm),
    /// A text without a JSON form, a setting of the app or an edit of the
    /// queue, which asks by itself where it must.
    Neither,
}

impl Command {
    pub const fn flags(&self) -> Flags {
        match self {
            Self::Status(args) => Flags::Read(args.read),
            Self::Doctor(read) => Flags::Read(*read),
            Self::Guide(Group(GuideCommand::List(list)))
            | Self::Pages(list)
            | Self::Dkms(DkmsCommand::List(list))
            | Self::Groups(GroupsCommand::List(list))
            | Self::Configs(ConfigsCommand::List(list))
            | Self::Merges(MergesCommand::List(list))
            | Self::Setup(SetupCommand::List(list)) => listed(list),
            Self::Guide(Group(GuideCommand::Show(show))) => Flags::Read(show.read),
            Self::Diagnostics(args) => Flags::Change(args.confirm),
            Self::Update(args) => Flags::Change(args.confirm),
            Self::Services(command) => services(command),
            Self::Toggle(command) => toggle(command),
            Self::Apps(AppsCommand::List(list)) => listed(&list.read),
            Self::Apps(AppsCommand::Install(args) | AppsCommand::Remove(args)) => {
                Flags::Change(args.confirm)
            }
            Self::Packages(command) => packages(command),
            Self::Kernels(command) => kernels(command),
            Self::Maintenance(command) => maintenance(command),
            Self::Dkms(DkmsCommand::Build(args)) => Flags::Change(args.confirm),
            Self::Locales(command) => locales(command),
            Self::Users(command) => users(command),
            Self::Groups(GroupsCommand::Add(args) | GroupsCommand::Remove(args)) => {
                Flags::Change(args.confirm)
            }
            Self::Boot(Group(command)) => boot(command),
            Self::Configs(ConfigsCommand::Edit(args)) => Flags::Change(args.confirm),
            Self::Merges(MergesCommand::Resolve(args)) => Flags::Change(args.confirm),
            Self::Network(Group(command)) => network(command),
            Self::Tweaks(Group(command)) => tweaks(command),
            Self::BootRepair(command) => boot_repair(command),
            Self::Setup(SetupCommand::Apply(args)) => Flags::Change(args.confirm),
            Self::Settings(Group(command)) => settings(command),
            Self::Queue(Group(command)) => queue(command),
            Self::Configs(ConfigsCommand::Show(_))
            | Self::Merges(MergesCommand::Show(_))
            | Self::Completions(_)
            | Self::Help(_) => Flags::Neither,
        }
    }

    /// The question of a change, `None` for a command that asks none.
    pub const fn confirm(&self) -> Option<Confirm> {
        match self.flags() {
            Flags::Change(confirm) => Some(confirm),
            Flags::Read(_) | Flags::Neither => None,
        }
    }
}

const fn listed(list: &ReadList) -> Flags {
    Flags::Read(Read { json: list.json })
}

const fn services(command: &ServicesCommand) -> Flags {
    match command {
        ServicesCommand::List(list) => listed(&list.read),
        ServicesCommand::Show(show) => Flags::Read(show.read),
        ServicesCommand::Start(args)
        | ServicesCommand::Stop(args)
        | ServicesCommand::Restart(args)
        | ServicesCommand::Reload(args)
        | ServicesCommand::Enable(args)
        | ServicesCommand::Disable(args)
        | ServicesCommand::Mask(args)
        | ServicesCommand::Unmask(args) => Flags::Change(args.confirm),
    }
}

const fn toggle(command: &ToggleCommand) -> Flags {
    match command {
        ToggleCommand::List(list) => listed(&list.read),
        ToggleCommand::Show(show) => Flags::Read(show.read),
        ToggleCommand::On(args) | ToggleCommand::Off(args) => Flags::Change(args.confirm),
    }
}

const fn packages(command: &PackagesCommand) -> Flags {
    match command {
        PackagesCommand::Search(search) => Flags::Read(search.read),
        PackagesCommand::Show(show) => Flags::Read(show.read),
        PackagesCommand::Install(install) => Flags::Change(install.confirm),
        PackagesCommand::Remove(args) => Flags::Change(args.confirm),
    }
}

const fn kernels(command: &KernelsCommand) -> Flags {
    match command {
        KernelsCommand::List(list) => listed(&list.read),
        KernelsCommand::Install(args)
        | KernelsCommand::Remove(args)
        | KernelsCommand::Headers(args)
        | KernelsCommand::Default(args) => Flags::Change(args.confirm),
    }
}

const fn maintenance(command: &MaintenanceCommand) -> Flags {
    match command {
        MaintenanceCommand::List(list)
        | MaintenanceCommand::Reset(ResetArgs {
            list: Some(ResetList::List(list)),
            entries: _,
            confirm: _,
        }) => listed(list),
        MaintenanceCommand::Run(args) => Flags::Change(args.confirm),
        MaintenanceCommand::Reset(ResetArgs {
            list: None,
            entries: _,
            confirm,
        }) => Flags::Change(*confirm),
    }
}

const fn locales(command: &LocalesCommand) -> Flags {
    match command {
        LocalesCommand::List(list) => listed(&list.read),
        LocalesCommand::Packs(PacksCommand::List(list)) => listed(list),
        LocalesCommand::Enable(args)
        | LocalesCommand::Disable(args)
        | LocalesCommand::System(args) => Flags::Change(args.confirm),
        LocalesCommand::Packs(PacksCommand::Install(args) | PacksCommand::Remove(args)) => {
            Flags::Change(args.confirm)
        }
    }
}

const fn users(command: &UsersCommand) -> Flags {
    match command {
        UsersCommand::List(list) => listed(&list.read),
        UsersCommand::Add(args) => Flags::Change(args.confirm),
        UsersCommand::Edit(args) => Flags::Change(args.confirm),
        UsersCommand::Password(args) => Flags::Change(args.confirm),
        UsersCommand::Lock(args) | UsersCommand::Unlock(args) => Flags::Change(args.confirm),
        UsersCommand::Remove(args) => Flags::Change(args.confirm),
    }
}

const fn boot(command: &BootCommand) -> Flags {
    match command {
        BootCommand::Show(read) | BootCommand::Entries(read) => Flags::Read(*read),
        BootCommand::Set(args) => Flags::Change(args.confirm),
        BootCommand::Param(
            ParamCommand::Add(ParamAdd { param, force: _ }) | ParamCommand::Remove(param),
        ) => Flags::Change(param.confirm),
    }
}

const fn network(command: &NetworkCommand) -> Flags {
    match command {
        NetworkCommand::Show(read) | NetworkCommand::PublicAddress(read) => Flags::Read(*read),
        NetworkCommand::Drivers(DriversCommand::List(list)) => listed(list),
        NetworkCommand::Drivers(
            DriversCommand::Blacklist(args)
            | DriversCommand::Allow(args)
            | DriversCommand::Load(args)
            | DriversCommand::Unload(args),
        ) => Flags::Change(args.confirm),
        NetworkCommand::Radio(args) => Flags::Change(args.confirm),
        NetworkCommand::Ping(_) | NetworkCommand::Traceroute(_) => Flags::Neither,
    }
}

const fn tweaks(command: &TweaksCommand) -> Flags {
    match command {
        TweaksCommand::List(list) => listed(list),
        TweaksCommand::Dns(args) => Flags::Change(args.confirm),
        TweaksCommand::WifiBackend(args) => Flags::Change(args.confirm),
        TweaksCommand::Hblock(args) => Flags::Change(args.confirm),
        TweaksCommand::UpdateFlag(args) => Flags::Change(args.confirm),
    }
}

const fn boot_repair(command: &BootRepairCommand) -> Flags {
    match command {
        BootRepairCommand::Show(read) => Flags::Read(*read),
        BootRepairCommand::Regenerate(args) => Flags::Change(args.confirm),
        BootRepairCommand::Reinstall(args) => Flags::Change(args.repair.confirm),
    }
}

const fn settings(command: &SettingsCommand) -> Flags {
    match command {
        SettingsCommand::List(list) => listed(list),
        SettingsCommand::Get(args) => Flags::Read(args.read),
        SettingsCommand::Set(_) => Flags::Neither,
    }
}

const fn queue(command: &QueueCommand) -> Flags {
    match command {
        QueueCommand::Show(read) => Flags::Read(*read),
        QueueCommand::Add(_) | QueueCommand::Remove(_) | QueueCommand::Clear(_) => Flags::Neither,
        QueueCommand::Apply(confirm) => Flags::Change(*confirm),
    }
}
