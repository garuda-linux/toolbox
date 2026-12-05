//! The command line's way to the root helper: pkexec as in the window, and
//! sudo when pkexec cannot ask (no polkit agent, not setuid root), since a
//! terminal is there to type the password in. Never after pkexec asked and
//! was refused, so nobody is asked twice. Before pkexec the command line
//! starts its own text agent ([`crate::agent`]).

use std::sync::Arc;

use tokio::process::Command;
use toolbox_cli::confirm::Prompt as _;
use toolbox_plan::ConfigFilePath;
use toolbox_plan::protocol::{Mode, ReadKind};
use toolbox_services::apply::{HelperLauncher, Inhibitor, Launcher};
use toolbox_state::Snapshot;
use toolbox_state::accounts::AccountLockFlags;
use toolbox_state::aur::{AurRoute, RouteKind};
use toolbox_system::{HelperFetch, HelperLocks, HelperReads, LockSource as _};

use super::out::{OutputSettings, warn};
use super::terminal::Terminal;

pub const SUDO_NOTE: &str = "pkexec is not available, asking through sudo";

pub struct Root {
    helper: HelperLauncher,
    /// Through pkexec for real: sudo asks in the terminal itself, and a dry
    /// run asks nobody.
    pkexec: bool,
}

impl Root {
    fn agent(&self) {
        if self.pkexec {
            crate::agent::ensure();
        }
    }
}

impl Launcher for Root {
    fn command(&self) -> Command {
        self.helper.command()
    }

    fn mode(&self) -> Mode {
        self.helper.mode()
    }

    fn prepare(&self) {
        self.agent();
    }

    fn inhibitor(&self) -> Inhibitor {
        self.helper.inhibitor()
    }

    fn fallback(&self) -> Option<Arc<dyn Launcher>> {
        let sudo = self.helper.through_sudo()?;
        Some(Arc::new(sudo))
    }
}

impl HelperReads for Root {
    fn read_command(&self, kind: ReadKind) -> std::process::Command {
        self.agent();
        self.helper.read_command(kind)
    }
}

impl HelperFetch for Root {
    fn fetch_command(&self, path: &ConfigFilePath) -> std::process::Command {
        self.agent();
        self.helper.fetch_command(path)
    }
}

/// How a read reaches the root helper: sudo at once on a terminal when pkexec
/// cannot raise at all, else pkexec.
pub fn helper(settings: OutputSettings) -> Root {
    let pkexec = HelperLauncher::from_process(toolbox_services::i18n::FALLBACK);
    if pkexec.pkexec_usable()
        || !(Terminal {
            color: settings.color,
        })
        .is_terminal()
    {
        return Root {
            pkexec: pkexec.mode() == Mode::Run,
            helper: pkexec,
        };
    }

    let sudo = pkexec.through_sudo();
    sudo.map_or(
        Root {
            helper: pkexec,
            pkexec: true,
        },
        |sudo| {
            warn(settings, SUDO_NOTE);
            Root {
                helper: sudo,
                pkexec: false,
            }
        },
    )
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
    Arc::new(helper(settings))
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
