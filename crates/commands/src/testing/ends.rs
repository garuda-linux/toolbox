use std::sync::Arc;

use tokio::process::Command as Process;
use toolbox_plan::protocol::Mode;
use toolbox_services::apply::Launcher;

/// A launcher whose helper ends at once, for a test that only looks whether
/// it was started.
pub struct Ends;

impl Ends {
    pub fn launcher() -> Arc<dyn Launcher> {
        Arc::new(Self)
    }
}

impl Launcher for Ends {
    fn command(&self) -> Process {
        Process::new("false")
    }

    fn mode(&self) -> Mode {
        Mode::DryRun
    }
}
