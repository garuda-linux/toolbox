//! The hotspot tool the Network page opens. The service takes every other
//! click.

use std::path::Path;

use toolbox_core::features::network::HOTSPOT_PROGRAM;

use super::App;
use crate::command::NetworkCommand;

impl App {
    /// The tool asks for root itself, as Maintenance's tools do.
    pub(super) fn run_network(&self, command: &NetworkCommand) {
        match command {
            NetworkCommand::OpenHotspot => {
                if let Some(launcher) = &self.launcher {
                    launcher.start(Path::new(HOTSPOT_PROGRAM), &[]);
                }
            }
            // The service takes these, see `hand_to_services`.
            NetworkCommand::StartService(_)
            | NetworkCommand::LoadDriver {
                module: _,
                action: _,
            }
            | NetworkCommand::Ping {
                host: _,
                count: _,
                timeout: _,
            }
            | NetworkCommand::Traceroute { host: _, hops: _ }
            | NetworkCommand::Blacklist { module: _, on: _ }
            | NetworkCommand::ToggleHotspot { wish: _ }
            | NetworkCommand::TogglePciutils { wish: _ }
            | NetworkCommand::Refresh
            | NetworkCommand::SetRadio {
                target: _,
                blocked: _,
            }
            | NetworkCommand::LookupAddress
            | NetworkCommand::ForgetAddress => {}
        }
    }
}
