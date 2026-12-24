use super::{
    AppCommand, BootCommand, BootRepairCommand, ConfigsCommand, HomeCommand, KernelCommand,
    LocaleCommand, MaintenanceCommand, NetworkCommand, PackagesCommand, ServiceCommand,
    UsersCommand,
};

impl AppCommand {
    /// Whether the user asks for a read again, with a page's refresh button
    /// or the Read Again of a banner.
    pub const fn reads_again(&self) -> bool {
        matches!(
            self,
            Self::ReadSystem
                | Self::Kernel(KernelCommand::Refresh)
                | Self::Home(HomeCommand::Refresh)
                | Self::Service(ServiceCommand::Refresh(_))
                | Self::Maintenance(MaintenanceCommand::Refresh)
                | Self::Boot(BootCommand::Refresh)
                | Self::Locale(LocaleCommand::Refresh)
                | Self::Network(NetworkCommand::Refresh)
                | Self::Packages(PackagesCommand::Refresh)
                | Self::Users(UsersCommand::Refresh)
                | Self::Configs(ConfigsCommand::Refresh)
                | Self::BootRepair(BootRepairCommand::Refresh)
        )
    }
}
