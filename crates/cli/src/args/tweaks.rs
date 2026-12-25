use core::str::FromStr;

use clap::builder::{PossibleValuesParser, TypedValueParser};
use clap::{Args, Subcommand};
use toolbox_plan::{DnsProvider, GarudaUpdateFlag, VariantArray, WifiBackend};

use super::net::OnOff;
use super::{Confirm, ReadList};

#[derive(Debug, Subcommand)]
pub enum TweaksCommand {
    /// List the DNS servers, the Wi-Fi backend, hblock and the options of
    /// garuda-update, each as it is now.
    #[command(after_help = "Example:\n  garuda-toolbox tweaks list --json")]
    List(ReadList),

    /// Choose the DNS servers NetworkManager uses.
    #[command(after_help = "Example:\n  garuda-toolbox tweaks dns cloudflare")]
    Dns(DnsArgs),

    /// Choose the program NetworkManager runs Wi-Fi with.
    #[command(after_help = "Example:\n  garuda-toolbox tweaks wifi-backend iwd")]
    WifiBackend(WifiBackendArgs),

    /// Block ads and trackers system-wide with hblock.
    #[command(after_help = "Example:\n  garuda-toolbox tweaks hblock on")]
    Hblock(HblockArgs),

    /// Switch an option of garuda-update.
    #[command(after_help = "Example:\n  garuda-toolbox tweaks update-flag update-aur on")]
    UpdateFlag(UpdateFlagArgs),
}

#[derive(Debug, Args)]
pub struct DnsArgs {
    #[arg(value_parser = named::<DnsProvider>())]
    pub provider: DnsProvider,

    #[command(flatten)]
    pub confirm: Confirm,
}

#[derive(Debug, Args)]
pub struct WifiBackendArgs {
    #[arg(value_parser = named::<WifiBackend>())]
    pub backend: WifiBackend,

    #[command(flatten)]
    pub confirm: Confirm,
}

#[derive(Debug, Args)]
pub struct HblockArgs {
    pub state: OnOff,

    #[command(flatten)]
    pub confirm: Confirm,
}

#[derive(Debug, Args)]
pub struct UpdateFlagArgs {
    #[arg(value_parser = named::<GarudaUpdateFlag>())]
    pub flag: GarudaUpdateFlag,

    pub state: OnOff,

    #[command(flatten)]
    pub confirm: Confirm,
}

#[derive(Debug, thiserror::Error)]
#[error("no value is called `{0}`")]
struct UnknownValue(String);

/// One of the values of `T`, by the name its `FromStr` reads. The possible
/// values are checked first, so the error stays a fallback.
pub(super) fn named<T>() -> impl TypedValueParser<Value = T>
where
    T: VariantArray + FromStr + Clone + Send + Sync + 'static,
    &'static str: From<&'static T>,
{
    PossibleValuesParser::new(T::VARIANTS.iter().map(<&str>::from))
        .try_map(|name: String| name.parse::<T>().map_err(|_unknown| UnknownValue(name)))
}
