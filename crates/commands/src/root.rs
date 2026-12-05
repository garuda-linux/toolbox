//! The command line's way to the root helper: pkexec as in the window, and
//! sudo when pkexec cannot ask (no polkit agent, not setuid root), since a
//! terminal is there to type the password in. Never after pkexec asked and
//! was refused, so nobody is asked twice.

use std::sync::Arc;

use tokio::process::Command;
use toolbox_cli::confirm::Prompt as _;
use toolbox_plan::protocol::Mode;
use toolbox_services::apply::{HelperLauncher, Launcher};
use toolbox_state::Snapshot;
use toolbox_state::accounts::AccountLockFlags;
use toolbox_state::aur::{AurRoute, RouteKind};
use toolbox_system::{HelperLocks, LockSource as _};

use super::out::{OutputSettings, warn};
use super::terminal::Terminal;

pub const SUDO_NOTE: &str = "pkexec is not available, asking through sudo";

struct CommandLine(HelperLauncher);

impl Launcher for CommandLine {
    fn command(&self) -> Command {
        self.0.command()
    }

    fn mode(&self) -> Mode {
        self.0.mode()
    }

    fn inhibitor(&self) -> toolbox_services::apply::Inhibitor {
        self.0.inhibitor()
    }

    fn fallback(&self) -> Option<Arc<dyn Launcher>> {
        let sudo = self.0.through_sudo()?;
        Some(Arc::new(sudo))
    }
}

/// How a read reaches the root helper: sudo at once on a terminal when pkexec
/// cannot raise at all, else pkexec.
pub fn helper(settings: OutputSettings) -> HelperLauncher {
    let pkexec = HelperLauncher::from_process(toolbox_services::i18n::FALLBACK);
    if pkexec.pkexec_usable()
        || !(Terminal {
            color: settings.color,
        })
        .is_terminal()
    {
        return pkexec;
    }

    pkexec.through_sudo().map_or(pkexec, |sudo| {
        warn(settings, SUDO_NOTE);
        sudo
    })
}

/// The lock flags as the helper names them, `None` while it does not answer.
pub fn locks(settings: OutputSettings) -> Option<AccountLockFlags> {
    HelperLocks(Arc::new(helper(settings)))
        .locks()
        .inspect_err(|problem| {
            tracing::warn!("the lock state of accounts is unknown: {problem:?}");
        })
        .ok()
        .map(AccountLockFlags)
}

/// How a change reaches the root helper: sudo after a run where pkexec could
/// not ask.
pub fn launcher(settings: OutputSettings) -> Arc<dyn Launcher> {
    Arc::new(CommandLine(helper(settings)))
}

/// Whether the command line starts the helper through sudo: pkexec cannot
/// ask on this terminal, and sudo can.
pub fn through_sudo(settings: OutputSettings) -> bool {
    let pkexec = HelperLauncher::from_process(toolbox_services::i18n::FALLBACK);

    !pkexec.pkexec_usable()
        && Terminal {
            color: settings.color,
        }
        .is_terminal()
        && pkexec.through_sudo().is_some()
}

/// The sudo route: sudo does not say which user asked, so the helper cannot
/// find the build folder through it. An AUR build then takes paru's own way.
pub fn sudo_route(settings: OutputSettings, snapshot: &mut Snapshot) {
    if through_sudo(settings) {
        mark_sudo_route(snapshot);
    }
}

/// Refuses the AUR route, as sudo does not say which user asked.
pub fn mark_sudo_route(snapshot: &mut Snapshot) {
    snapshot.insert(AurRoute::Refused {
        kind: RouteKind::ThroughSudo,
        detail: "the helper runs through sudo".to_owned(),
    });
}
