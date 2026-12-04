//! The Network page's clicks that need no run: the queued blacklist and
//! hotspot tool, the radios and the address. A refused one stays on the
//! page until dismissed or the next blacklist click is taken. Also the
//! reads that came in.

#[cfg(test)]
mod tests;

use toolbox_core::ChangeSet;
use toolbox_core::features::PlanEnd;
use toolbox_core::features::network::{
    HOTSPOT_PACKAGE, PCIUTILS_PACKAGE, Refusal, queue_blacklist, toggle_install,
};
use toolbox_core::features::packages::queue::toggle;
use toolbox_plan::{KernelModule, Toggle, UnitScope};
use toolbox_state::Snapshot;
use toolbox_state::network::RadioSwitch;
use toolbox_system::ConnectivityCheck;

use super::jobs::{Jobs, Landed};
use super::{Address, Network, NetworkRefusal, settled};
use crate::command::{AppCommand, NetworkCommand, ServiceCommand};
use crate::page::PageId;
use crate::page_service::{Handled, PageService, dismissed};
use crate::refused::{Refused, queue, queue_or_keep, queue_or_refuse};

impl Network {
    pub const fn refusal(&self) -> Option<&NetworkRefusal> {
        self.refusal.as_ref()
    }

    pub fn set_refusal(&mut self, refusal: Option<NetworkRefusal>) {
        self.refusal = refusal;
    }

    fn blacklist(
        &mut self,
        module: &KernelModule,
        on: Toggle,
        changes: &ChangeSet,
        snapshot: &Snapshot,
    ) -> Handled {
        let subject = module.as_str().to_owned();
        queue_or_refuse(&mut self.refusal, subject, changes, |changes| {
            queue_blacklist(module, on, changes, snapshot)
        })
    }
}

impl PageService for Network {
    fn handle(
        &mut self,
        command: &AppCommand,
        changes: &ChangeSet,
        snapshot: &Snapshot,
    ) -> Handled {
        let AppCommand::Network(command) = command else {
            return Handled::Passed;
        };

        match command {
            NetworkCommand::Blacklist { module, on } => {
                self.blacklist(module, *on, changes, snapshot)
            }
            NetworkCommand::ToggleHotspot => queue(changes, |changes| {
                toggle_install(&HOTSPOT_PACKAGE, changes, snapshot);
            }),
            NetworkCommand::TogglePciutils { wish } => {
                queue_or_keep(&mut self.refusal, changes, |changes| {
                    toggle(&PCIUTILS_PACKAGE, *wish, snapshot, changes).map_err(|refused| {
                        Refused::new(
                            Refusal::Package(refused.refusal),
                            refused.subject.as_str().to_owned(),
                        )
                    })
                })
            }
            // The page also lists the system's units, which App reads in.
            NetworkCommand::Refresh => {
                self.refresh();
                Handled::answers(vec![
                    AppCommand::ReadSystem,
                    AppCommand::Service(ServiceCommand::Refresh(UnitScope::System)),
                ])
            }
            NetworkCommand::SetRadio { target, blocked } => {
                let switch = if *blocked {
                    RadioSwitch::Block
                } else {
                    RadioSwitch::Unblock
                };

                self.set_radio(*target, switch);
                Handled::taken()
            }
            NetworkCommand::LookupAddress => {
                self.lookup_address();
                Handled::taken()
            }
            NetworkCommand::ForgetAddress => {
                self.forget_address();
                Handled::taken()
            }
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
            | NetworkCommand::OpenHotspot => Handled::Passed,
        }
    }

    fn dismiss_refusal(&mut self, page: PageId) -> bool {
        dismissed(page, PageId::Network, || self.set_refusal(None))
    }

    fn take(&mut self, page: PageId, _snapshot: &Snapshot) -> Vec<AppCommand> {
        if page == PageId::Network {
            self.open();
        }

        let landed: Vec<Landed> = self.jobs.as_ref().map(Jobs::landed).unwrap_or_default();
        for result in landed {
            match result {
                Landed::Status(status) => {
                    self.status = Some(status);
                    self.status_reading = false;
                }
                Landed::Connectivity(state) => self.connectivity = Some(state),
                Landed::Hardware(lists) => self.hardware = Some(lists),
                Landed::Interfaces(cards) => self.interfaces = cards,
                Landed::Address(_) if self.address == Address::Forgotten => {
                    self.address = Address::NotAsked;
                }
                Landed::Address(answer) => self.address = settled(answer),
                Landed::Radio(result) => {
                    if let Err(error) = &result {
                        let reason = error.reason().unwrap_or_else(|| "not available".to_owned());
                        tracing::warn!("the radio switch failed: {reason}");
                    }

                    self.radio_failed = result.is_err();
                    if let Some(jobs) = &self.jobs {
                        jobs.read_status();
                    }
                }
            }
        }

        Vec::new()
    }

    /// A plan may have changed drivers, services or packages. Read again,
    /// once the page was opened, without a fresh check.
    fn plan_finished(&mut self, _end: PlanEnd) -> Vec<AppCommand> {
        if self.opened {
            self.read_all(ConnectivityCheck::Last);
        }

        Vec::new()
    }
}
