//! Driver loads, service starts and the tests run at once in the Console. The
//! service takes the other clicks.

use std::path::Path;

use toolbox_core::features::network::{
    HOTSPOT_PROGRAM, Refusal, driver_kind, plan_load, plan_ping, plan_start, plan_traceroute,
    plan_unload,
};
use toolbox_plan::Plan;
use toolbox_state::network::drivers::ModuleFacts;

use super::App;
use crate::command::{DriverAction, NetworkCommand};
use crate::refused::Refused;

impl App {
    pub(super) fn run_network(&mut self, command: NetworkCommand) {
        match command {
            NetworkCommand::StartService(unit) => {
                if let Some(plan) = plan_start(unit) {
                    self.run_for_network(plan, unit.unit().to_owned());
                }
            }
            NetworkCommand::LoadDriver { module, action } => {
                let plan = match action {
                    DriverAction::Load => plan_load(
                        &module,
                        driver_kind(&module, self.seen.part::<ModuleFacts>()),
                    ),
                    DriverAction::Unload => plan_unload(&module),
                };

                self.run_for_network(plan, module.to_string());
            }
            NetworkCommand::Ping {
                host,
                count,
                timeout,
            } => {
                let name = host.to_string();
                self.run_for_network(plan_ping(host, count, timeout), name);
            }
            NetworkCommand::Traceroute { host, hops } => {
                let name = host.to_string();
                self.run_for_network(plan_traceroute(host, hops), name);
            }
            NetworkCommand::OpenHotspot => self.open_hotspot(),
            // The service takes these, see `hand_to_services`.
            NetworkCommand::Blacklist { module: _, on: _ }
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

    /// A run the page starts at once. One the Console refused stays on
    /// the page, naming `subject`.
    fn run_for_network(&mut self, plan: Plan, subject: String) {
        if self.run_at_once(plan).is_none() {
            let refused = Refused::new(Refusal::Busy, subject);
            self.services.network.set_refusal(Some(refused));
        }
    }

    /// The tool asks for root itself, as Maintenance's tools do.
    fn open_hotspot(&self) {
        if let Some(launcher) = &self.launcher {
            launcher.start(Path::new(HOTSPOT_PROGRAM), &[]);
        }
    }
}
