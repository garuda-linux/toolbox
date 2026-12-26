//! The suites, under the names the scripts and the CI run them by.

#[cfg(test)]
mod tests;

use strum::VariantArray as _;

use super::{
    Step, about, appmenu, boot, bootrepair, components, configs, diagnostics, discover, gaming,
    guide, home, kernels, locales, maintenance, network, packages, services, settings, setup,
    tweaks, users,
};

/// The declaration order is the one `all` runs them in.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, strum::EnumString, strum::IntoStaticStr, strum::VariantArray,
)]
#[strum(serialize_all = "kebab-case")]
pub enum Suite {
    /// First, as its Review and Apply… refuses only while nothing is queued.
    Appmenu,
    Home,
    Setup,
    Components,
    Gaming,
    Discover,
    Packages,
    PackagesAur,
    Services,
    Tweaks,
    Kernels,
    Locales,
    Network,
    Users,
    Configs,
    Bootrepair,
    Boot,
    Maintenance,
    Diagnostics,
    Settings,
    Guide,
    About,
    PackagesArch,
    PackagesAurOrders,
    QueueHeld,
    ServicesSystemd,
    ServicesSession,
}

/// What a suite needs to run. `all` leaves out every suite that needs
/// something, so a script runs it by name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Needs {
    Nothing,
    /// pacman's databases, which only an Arch system has.
    Pacman,
    /// systemd on a system bus, which the Arch runner lacks.
    Systemd,
    /// systemd with NetworkManager enabled, the one unit the session lives
    /// on that a machine has under the same name whatever desktop it runs.
    NetworkManager,
    /// The queue held from the start, as `queue apply` in a terminal holds
    /// it. It refuses every Apply until the suite releases it.
    HeldQueue,
}

impl Suite {
    pub const fn needs(self) -> Needs {
        match self {
            Self::Appmenu
            | Self::Home
            | Self::Setup
            | Self::Components
            | Self::Gaming
            | Self::Discover
            | Self::Packages
            | Self::PackagesAur
            | Self::Services
            | Self::Tweaks
            | Self::Kernels
            | Self::Locales
            | Self::Network
            | Self::Users
            | Self::Configs
            | Self::Bootrepair
            | Self::Boot
            | Self::Maintenance
            | Self::Diagnostics
            | Self::Settings
            | Self::Guide
            | Self::About => Needs::Nothing,
            Self::PackagesArch | Self::PackagesAurOrders => Needs::Pacman,
            Self::QueueHeld => Needs::HeldQueue,
            Self::ServicesSystemd => Needs::Systemd,
            Self::ServicesSession => Needs::NetworkManager,
        }
    }

    pub fn steps(self) -> Vec<Step> {
        match self {
            Self::Appmenu => appmenu::steps(),
            Self::Home => home::steps(),
            Self::Setup => setup::steps(),
            Self::Components => components::steps(),
            Self::Gaming => gaming::steps(),
            Self::Discover => discover::steps(),
            Self::Packages => packages::steps(),
            Self::PackagesAur => packages::aur_steps(),
            Self::Services => services::steps(),
            Self::Tweaks => tweaks::steps(),
            Self::Kernels => kernels::steps(),
            Self::Locales => locales::steps(),
            Self::Network => network::steps(),
            Self::Users => users::steps(),
            Self::Configs => configs::steps(),
            Self::Bootrepair => bootrepair::steps(),
            Self::Boot => boot::steps(),
            Self::Maintenance => maintenance::steps(),
            Self::Diagnostics => diagnostics::steps(),
            Self::Settings => settings::steps(),
            Self::Guide => guide::steps(),
            Self::About => about::steps(),
            Self::PackagesArch => packages::arch_steps(),
            Self::PackagesAurOrders => packages::aur_orders_steps(),
            Self::QueueHeld => home::held_steps(),
            Self::ServicesSystemd => services::systemd_steps(),
            Self::ServicesSession => services::session_steps(),
        }
    }
}

/// The steps of the suite of that name, or of `all`.
pub fn steps(name: &str) -> Option<Vec<Step>> {
    if name == "all" {
        let all = Suite::VARIANTS
            .iter()
            .filter(|suite| suite.needs() == Needs::Nothing);

        return Some(all.flat_map(|suite| suite.steps()).collect());
    }

    name.parse::<Suite>().ok().map(Suite::steps)
}
