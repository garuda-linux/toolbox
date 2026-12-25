//! The command line's way to the root helper: pkexec as in the window, and
//! sudo when pkexec cannot ask (no polkit agent, not setuid root), since a
//! terminal is there to type the password in. Never after pkexec asked and
//! was refused, so nobody is asked twice. Before pkexec the command line
//! starts its own text agent ([`crate::agent`]).

#[cfg(test)]
mod tests;

use std::sync::Arc;

use tokio::process::Command;
use toolbox_cli::confirm::Prompt as _;
use toolbox_plan::protocol::{Mode, ReadKind};
use toolbox_plan::{BuildRun, ConfigFilePath};
use toolbox_services::apply::{HelperLauncher, Inhibitor, Launcher};
use toolbox_state::Snapshot;
use toolbox_state::accounts::AccountLockFlags;
use toolbox_state::aur::{AurRoute, RouteKind};
use toolbox_system::pkexec::Refusal;
use toolbox_system::{AgentError, HelperFetch, HelperLocks, HelperReads, LockSource as _};

use super::out::{OutputSettings, warn};
use super::terminal::Terminal;

pub const SUDO_NOTE: &str = "pkexec is not available, asking through sudo";

/// A command in the background starts no text agent of its own.
pub const NO_AGENT_NOTE: &str = "no polkit agent can ask for the password, asking through sudo";

pub struct Root {
    helper: HelperLauncher,
    /// Through pkexec for real: sudo asks in the terminal itself, and a dry
    /// run asks nobody.
    pkexec: bool,
}

impl Root {
    fn agent(&self) -> Result<(), Arc<AgentError>> {
        if self.pkexec {
            crate::agent::ensure()
        } else {
            Ok(())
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

    fn prepare(&self) -> Result<(), Arc<AgentError>> {
        self.agent()
    }

    fn inhibitor(&self) -> Inhibitor {
        self.helper.inhibitor()
    }

    fn may_refuse(&self, code: Option<i32>) -> bool {
        self.helper.may_refuse(code)
    }

    fn refusal(&self, code: Option<i32>, stderr: &str) -> Option<Refusal> {
        self.helper.refusal(code, stderr)
    }

    fn fallback(&self) -> Option<Arc<dyn Launcher>> {
        let sudo = self.helper.through_sudo()?;
        Some(Arc::new(sudo))
    }

    fn remove_built(&self, runs: &[BuildRun]) {
        self.helper.remove_built(runs);
    }
}

impl HelperReads for Root {
    fn read_command(&self, kind: ReadKind) -> std::process::Command {
        // toolbox-lint: allow(discarded-result) Logged there, and a desktop agent may still ask.
        self.agent().ok();
        self.helper.read_command(kind)
    }
}

impl HelperFetch for Root {
    fn fetch_command(&self, path: &ConfigFilePath) -> std::process::Command {
        // toolbox-lint: allow(discarded-result) Logged there, and a desktop agent may still ask.
        self.agent().ok();
        self.helper.fetch_command(path)
    }
}

/// How a read reaches the root helper: sudo at once on a terminal when pkexec
/// cannot raise at all, else pkexec.
pub fn helper(settings: OutputSettings) -> Root {
    let pkexec = HelperLauncher::from_process(toolbox_services::i18n::FALLBACK);
    if let Some(sudo) = sudo_instead(&pkexec, settings) {
        warn(settings, SUDO_NOTE);
        return Root {
            helper: sudo,
            pkexec: false,
        };
    }

    Root {
        pkexec: pkexec.mode() == Mode::Run,
        helper: pkexec,
    }
}

/// The helper through sudo when pkexec cannot raise and there is a terminal
/// to ask on.
fn sudo_instead(pkexec: &HelperLauncher, settings: OutputSettings) -> Option<HelperLauncher> {
    let terminal = Terminal {
        color: settings.color,
    };

    if pkexec.pkexec_usable() || !terminal.is_terminal() {
        return None;
    }

    pkexec.through_sudo()
}

/// The lock flags as the helper names them, `None` while it does not answer.
pub fn locks(settings: OutputSettings) -> Option<AccountLockFlags> {
    HelperLocks(Arc::new(helper(settings)))
        .locks(&Arc::default())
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

    sudo_instead(&pkexec, settings).is_some()
}

/// The split AUR path does not run through sudo, though sudo keeps the
/// socket that names the caller (`docs/agents/security.md`). An AUR build
/// then takes paru's own way.
pub fn sudo_route(settings: OutputSettings, snapshot: &mut Snapshot) {
    if through_sudo(settings) {
        mark_sudo_route(snapshot);
    }
}

pub fn mark_sudo_route(snapshot: &mut Snapshot) {
    snapshot.insert(AurRoute::Refused(RouteKind::ThroughSudo));
}
