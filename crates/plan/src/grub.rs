//! GRUB as the Boot options page sees it: the variables of
//! `/etc/default/grub`, the settings the page may change there, and the
//! menu of `grub.cfg`. Pure text work: the probe reads with it, the helper
//! writes with it, so both agree on what a variable's value is.

mod change;
mod defaults;
mod menu;
mod parameters;
mod replaced;
mod setting;
mod timeout;

pub use change::{ParametersChange, ParametersChangeError};
pub use defaults::is_whole_value;
pub use menu::{GrubMenu, GrubPlatform, MenuEntry, MenuPosition};
pub use parameters::{InvalidKernelParametersError, KernelParameters};
pub use replaced::ReplacedValue;
pub use setting::{
    DefaultEntry, GrubKey, GrubSetting, GrubSettings, GrubState, InvalidGrubSettingsError,
};
pub use timeout::GrubTimeout;

/// The file the page edits, relative to `/`. A system without it does
/// not boot with GRUB, and the helper never creates it.
pub const GRUB_DEFAULTS: &str = "etc/default/grub";

pub const GRUB_DEFAULTS_BACKUP: &str = "grub.bak";

/// The generated menu, relative to `/`. Usually readable by root alone.
pub const GRUB_CONFIG: &str = "boot/grub/grub.cfg";

/// Relative to `/`. The kernel makes it only when UEFI started the system,
/// which decides the branches of `grub.cfg` GRUB runs.
pub const EFI_FIRMWARE: &str = "sys/firmware/efi";
