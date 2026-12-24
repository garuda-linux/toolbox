use core::str::FromStr;

use clap::{Args, Subcommand, ValueEnum};
use toolbox_plan::{InvalidPageNameError, PageName};
use toolbox_state::diagnostics::Selection;

use super::change::{EntryArgs, EntryShow, UnitArgs, UnitChange, UnitShow};
use super::{Confirm, ReadList};

#[derive(Debug, Args)]
pub struct Diagnostics {
    /// The report: inxi, garuda-health, systemd-analyze, journalctl,
    /// pacman, dmesg, or all.
    pub report: Report,

    /// Upload the report as an encrypted paste and print its link.
    #[arg(long)]
    pub upload: bool,

    #[command(flatten)]
    pub confirm: Confirm,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Report(pub Selection);

#[derive(Debug, Subcommand)]
pub enum ServicesCommand {
    /// List the services and their state.
    #[command(after_help = "Example:\n  garuda-toolbox services list --user")]
    List(ServicesList),

    /// Show one service: its description, its state and whether it starts
    /// at boot.
    #[command(after_help = "Example:\n  garuda-toolbox services show bluetooth")]
    Show(UnitShow),

    /// Start a service now. Nothing to do when it runs already.
    #[command(after_help = "Example:\n  garuda-toolbox services start bluetooth.service")]
    Start(UnitArgs),

    /// Stop a service now. Nothing to do when it is not running.
    #[command(after_help = "Example:\n  garuda-toolbox services stop bluetooth.service")]
    Stop(UnitArgs),

    /// Restart a service now.
    #[command(after_help = "Example:\n  garuda-toolbox services restart sshd.service")]
    Restart(UnitArgs),

    /// Reload a service's configuration now.
    #[command(after_help = "Example:\n  garuda-toolbox services reload sshd.service")]
    Reload(UnitArgs),

    /// Start a service at boot.
    #[command(after_help = "Example:\n  garuda-toolbox services enable sshd.service --yes")]
    Enable(UnitArgs),

    /// Stop starting a service at boot.
    #[command(after_help = "Example:\n  garuda-toolbox services disable sshd.service")]
    Disable(UnitArgs),

    /// Mask a service, so nothing can start it.
    #[command(after_help = "Example:\n  garuda-toolbox services mask cups.service")]
    Mask(UnitArgs),

    /// Unmask a masked service.
    #[command(after_help = "Example:\n  garuda-toolbox services unmask cups.service")]
    Unmask(UnitArgs),
}

/// A services command that changes nothing.
#[derive(Debug)]
pub enum ServicesRead<'a> {
    List(&'a ServicesList),
    Show(&'a UnitShow),
}

/// What a services command does: read, or change a unit.
#[derive(Debug)]
pub enum ServicesAction<'a> {
    Read(ServicesRead<'a>),
    Change(UnitChange, &'a UnitArgs),
}

impl ServicesCommand {
    pub const fn action(&self) -> ServicesAction<'_> {
        match self {
            Self::List(list) => ServicesAction::Read(ServicesRead::List(list)),
            Self::Show(show) => ServicesAction::Read(ServicesRead::Show(show)),
            Self::Start(unit) => ServicesAction::Change(UnitChange::Start, unit),
            Self::Stop(unit) => ServicesAction::Change(UnitChange::Stop, unit),
            Self::Restart(unit) => ServicesAction::Change(UnitChange::Restart, unit),
            Self::Reload(unit) => ServicesAction::Change(UnitChange::Reload, unit),
            Self::Enable(unit) => ServicesAction::Change(UnitChange::Enable, unit),
            Self::Disable(unit) => ServicesAction::Change(UnitChange::Disable, unit),
            Self::Mask(unit) => ServicesAction::Change(UnitChange::Mask, unit),
            Self::Unmask(unit) => ServicesAction::Change(UnitChange::Unmask, unit),
        }
    }
}

#[derive(Debug, Args)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is a flag of its own on the command line"
)]
pub struct ServicesList {
    /// Your own services instead of the system's.
    #[arg(long)]
    pub user: bool,

    /// Only the running services.
    #[arg(long, conflicts_with = "failed")]
    pub running: bool,

    /// Only the failed services.
    #[arg(long)]
    pub failed: bool,

    /// Only the services that start at boot.
    #[arg(long, conflicts_with_all = ["disabled", "masked"])]
    pub enabled: bool,

    /// Only the services that could start at boot but do not. A static
    /// unit has no such switch.
    #[arg(long, conflicts_with = "masked")]
    pub disabled: bool,

    /// Only the masked services, which cannot start at all.
    #[arg(long)]
    pub masked: bool,

    /// Only the stopped services that did not fail.
    #[arg(long, conflicts_with_all = ["running", "failed"])]
    pub dead: bool,

    #[command(flatten)]
    pub read: ReadList,
}

#[derive(Debug, Subcommand)]
pub enum ToggleCommand {
    /// List the switches and whether each is on.
    #[command(after_help = "Example:\n  garuda-toolbox toggle list --page gaming")]
    List(ToggleList),

    /// Show one switch: its page, whether it is on and what it installs.
    #[command(after_help = "Example:\n  garuda-toolbox toggle show pipewire-support")]
    Show(EntryShow),

    /// Turn a switch on, with what it needs.
    #[command(after_help = "Example:\n  garuda-toolbox toggle on pipewire-support")]
    On(EntryArgs),

    /// Turn a switch off.
    #[command(after_help = "Example:\n  garuda-toolbox toggle off bluetooth-support --yes")]
    Off(EntryArgs),
}

#[derive(Debug, Args)]
pub struct ToggleList {
    /// Only the switches of this page.
    #[arg(long, value_enum)]
    pub page: Option<TogglePage>,

    /// Only the switches that are on.
    #[arg(long, conflicts_with = "off")]
    pub on: bool,

    /// Only the switches that are off.
    #[arg(long)]
    pub off: bool,

    #[command(flatten)]
    pub read: ReadList,
}

/// The pages made of switches.
#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum TogglePage {
    Components,
    #[value(name = "system-settings", alias = "tweaks")]
    Tweaks,
    Gaming,
    Setup,
}

#[derive(Debug, Subcommand)]
pub enum AppsCommand {
    /// List the apps of the catalog and whether each is installed.
    #[command(after_help = "Example:\n  garuda-toolbox apps list --category internet")]
    List(AppsList),

    /// Install an app of the catalog.
    #[command(after_help = "Example:\n  garuda-toolbox apps install firefox")]
    Install(EntryArgs),

    /// Remove an app of the catalog.
    #[command(
        visible_alias = "uninstall",
        after_help = "Example:\n  garuda-toolbox apps remove firefox --yes"
    )]
    Remove(EntryArgs),
}

#[derive(Debug, Args)]
pub struct AppsList {
    /// Only the apps of this category.
    #[arg(long, value_name = "CATEGORY", value_parser = category)]
    pub category: Option<PageName>,

    /// Only the installed apps.
    #[arg(long)]
    pub installed: bool,

    #[command(flatten)]
    pub read: ReadList,
}

#[derive(Debug, Args)]
pub struct Update {
    /// Also update the AUR packages, with paru as you.
    #[arg(long)]
    pub aur: bool,

    #[command(flatten)]
    pub confirm: Confirm,
}

/// A clap value parser, whose error clap prints as the usage error.
impl FromStr for Report {
    type Err = ReportError;

    fn from_str(text: &str) -> Result<Self, ReportError> {
        text.parse()
            .map(Self)
            .map_err(|_unknown| ReportError(text.to_owned()))
    }
}

#[derive(Debug, thiserror::Error)]
#[error("`{0}` is no report, see `garuda-toolbox diagnostics --help`")]
pub struct ReportError(String);

/// The categories are file names in small letters.
fn category(value: &str) -> Result<PageName, InvalidPageNameError> {
    PageName::new(value.to_lowercase())
}
