//! Restarting the computer through logind, which asks polkit itself.

use core::fmt::Debug;

use tokio::runtime::Handle;
use toolbox_plan::protocol::RealRun;
use toolbox_system::CallError;

use crate::spawn::spawn_logged;
use crate::waking::Waking;

/// Restarts the machine. Tests and dry runs restart nothing.
pub trait Power: Debug + Send + Sync {
    /// Asks for the restart. Only a refusal comes back, through `refused`,
    /// which wakes the window: a restart that works ends the app.
    fn restart(&self, refused: Waking<CallError>);
}

#[derive(Debug)]
pub struct Logind {
    runtime: Handle,
    real: RealRun,
}

/// Logs the restart instead, for the dry run and its self-test.
#[derive(Debug)]
pub struct DryRunPower;

impl Logind {
    pub const fn new(runtime: Handle, real: RealRun) -> Self {
        Self { runtime, real }
    }
}

impl Power for Logind {
    fn restart(&self, refused: Waking<CallError>) {
        let real = self.real;

        spawn_logged(&self.runtime, "restart", async move {
            if let Err(error) = toolbox_system::reboot(real).await {
                tracing::warn!("no restart: {error}");
                refused.send(error);
            }
        });
    }
}

impl Power for DryRunPower {
    fn restart(&self, _refused: Waking<CallError>) {
        tracing::info!("dry run: the computer would restart now");
    }
}
