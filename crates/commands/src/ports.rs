//! The adapters of the command line that act at once or leave the machine:
//! the real ones, or the stand-ins of a dry run. Reads of the machine are
//! real in every mode.

#[cfg(test)]
mod tests;

use std::sync::Arc;

use toolbox_cli::args::Confirm;
use toolbox_plan::protocol::Mode;
use toolbox_privatebin::{PrivateBinTransport, Transport};
use toolbox_services::address::{AddressSource, KdeGeoIp};
use toolbox_services::apply::{HelperLauncher, Launcher as _};
use toolbox_services::diagnostics::DryRunTransport;
use toolbox_services::dry_run::{DryRunActions, DryRunAddress, SampleMirrors};
use toolbox_services::i18n::FALLBACK;
use toolbox_system::mirrors::{MirrorRanking, RateMirrors};
use toolbox_system::{NetworkActions, SystemActions};

/// The mode of this process, set by `GARUDA_TOOLBOX_HELPER`.
pub fn mode() -> Mode {
    HelperLauncher::from_process(FALLBACK).mode()
}

/// [`mode`] of a change, a dry run with `--dry-run` too.
pub fn mode_of(confirm: Confirm) -> Mode {
    if confirm.dry_run {
        Mode::DryRun
    } else {
        mode()
    }
}

pub fn radios(mode: Mode) -> Arc<dyn NetworkActions> {
    match mode.real_run() {
        Some(real) => Arc::new(SystemActions::system(real)),
        None => Arc::new(DryRunActions),
    }
}

pub fn mirrors(mode: Mode) -> Box<dyn MirrorRanking> {
    match mode.real_run() {
        Some(real) => Box::new(RateMirrors::system(real)),
        None => Box::new(SampleMirrors),
    }
}

pub fn address(mode: Mode) -> Box<dyn AddressSource> {
    match mode.real_run() {
        Some(real) => Box::new(KdeGeoIp::new(real)),
        None => Box::new(DryRunAddress),
    }
}

pub fn upload(mode: Mode) -> Arc<dyn Transport> {
    match mode.real_run() {
        Some(real) => Arc::new(PrivateBinTransport::new(real)),
        None => Arc::new(DryRunTransport),
    }
}
