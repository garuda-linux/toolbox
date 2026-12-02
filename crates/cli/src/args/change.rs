//! The arguments of the commands that change the system. Names are only
//! shaped here, the app checks them against the system and the catalogs.

use clap::{Args, Subcommand, ValueEnum};
use toolbox_plan::{EntryId, PackageName, Reason, UnitName};

use super::{Confirm, KernelsList, Read, ReadList};

#[derive(Debug, Args)]
pub struct UnitArgs {
    /// The unit, for example `bluetooth.service`. Without a type it is a
    /// service.
    #[arg(value_parser = unit)]
    pub unit: UnitName,

    /// One of your own services instead of the system's.
    #[arg(long)]
    pub user: bool,

    #[command(flatten)]
    pub confirm: Confirm,
}

#[derive(Debug, Args)]
pub struct UnitShow {
    /// The unit, for example `bluetooth.service`. Without a type it is a
    /// service.
    #[arg(value_parser = unit)]
    pub unit: UnitName,

    /// One of your own services instead of the system's.
    #[arg(long)]
    pub user: bool,

    #[command(flatten)]
    pub read: Read,
}

/// One switch to read, by its id as `toggle list` prints it.
#[derive(Debug, Args)]
pub struct EntryShow {
    /// The id, as the list command prints it.
    pub id: EntryId,

    #[command(flatten)]
    pub read: Read,
}

/// One catalog entry by its id, as `toggle list` or `apps list` prints it.
#[derive(Debug, Args)]
pub struct EntryArgs {
    /// The id, as the list command prints it.
    pub id: EntryId,

    #[command(flatten)]
    pub confirm: Confirm,
}

#[derive(Debug, Subcommand)]
pub enum MaintenanceCommand {
    /// List the tasks and repairs and whether each can run here.
    #[command(after_help = "Example:\n  garuda-toolbox maintenance list")]
    List(ReadList),

    /// Run a task or repair now, as its Run button does.
    #[command(
        after_help = "Examples:\n  garuda-toolbox maintenance run clean-package-cache\n  \
                            garuda-toolbox maintenance run remote-full-fix --yes"
    )]
    Run(TaskArgs),

    /// Put programs' settings back to Garuda's own, from /etc/skel. The
    /// replaced files are kept as backups beside them.
    #[command(after_help = "Examples:\n  garuda-toolbox maintenance reset list\n  \
                            garuda-toolbox maintenance reset bash fish")]
    Reset(ResetArgs),
}

#[derive(Debug, Args)]
#[command(args_conflicts_with_subcommands = true, subcommand_negates_reqs = true)]
pub struct ResetArgs {
    #[command(subcommand)]
    pub list: Option<ResetList>,

    /// The settings, as `maintenance reset list` prints them.
    #[arg(required = true)]
    pub entries: Vec<EntryId>,

    #[command(flatten)]
    pub confirm: Confirm,
}

#[derive(Debug, Subcommand)]
pub enum ResetList {
    /// List the settings that can be reset, with the files each replaces.
    #[command(after_help = "Example:\n  garuda-toolbox maintenance reset list --json")]
    List(ReadList),
}

#[derive(Debug, Args)]
pub struct TaskArgs {
    /// The task, as `maintenance list` prints it. A repair that reinstalls
    /// or wipes asks for its name to be typed, or takes `--yes`.
    pub task: EntryId,

    #[command(flatten)]
    pub confirm: Confirm,
}

#[derive(Debug, Subcommand)]
pub enum KernelsCommand {
    /// List the kernels: installed, running, available.
    #[command(after_help = "Example:\n  garuda-toolbox kernels list --json")]
    List(KernelsList),

    /// Install a kernel. It is used after the next restart.
    #[command(after_help = "Example:\n  garuda-toolbox kernels install linux-lts")]
    Install(KernelArgs),

    /// Remove an installed kernel. The running one stays.
    #[command(
        visible_alias = "uninstall",
        after_help = "Example:\n  garuda-toolbox kernels remove linux-zen"
    )]
    Remove(KernelArgs),

    /// Install the headers of an installed kernel, for DKMS modules.
    #[command(after_help = "Example:\n  garuda-toolbox kernels headers linux")]
    Headers(KernelArgs),

    /// Boot an installed kernel by default, through the boot menu.
    #[command(
        visible_alias = "set-default",
        after_help = "Example:\n  garuda-toolbox kernels default linux-lts"
    )]
    Default(KernelArgs),
}

#[derive(Debug, Args)]
pub struct KernelArgs {
    /// The kernel's package, as `kernels list` prints it.
    pub kernel: PackageName,

    #[command(flatten)]
    pub confirm: Confirm,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum UnitChange {
    Start,
    Stop,
    Restart,
    Reload,
    Enable,
    Disable,
    Mask,
    Unmask,
}

/// A unit as systemctl takes it: a name without a known type is a service.
fn unit(text: &str) -> Result<UnitName, String> {
    match UnitName::new(text) {
        Err(error) if error.reason() == Reason::UnknownUnitType => {
            UnitName::new(format!("{text}.service")).map_err(|_suffixed| error.to_string())
        }
        named => named.map_err(|error| error.to_string()),
    }
}
