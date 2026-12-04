#[cfg(test)]
mod tests;

use toolbox_plan::{DiskDevice, RepairRoot, RootLayout, Toggle};

use super::{Disk, Esp, Firmware, RepairFacts, System, Target};
use crate::features::PlanEnd;

/// What the app runs on: the live ISO, where Boot Repair belongs, or an
/// installed system.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Booted {
    Live,
    Installed,
}

impl Booted {
    pub const fn of_live(live: bool) -> Self {
        if live { Self::Live } else { Self::Installed }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Offer {
    /// Neither the live ISO nor the test flag.
    #[default]
    Hidden,
    Live,
    /// Shown by the flag on an installed system.
    Test,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Facts {
    #[default]
    NotAsked,
    Loading,
    Failed,
    Known(RepairFacts),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Progress {
    #[default]
    None,
    /// Sent to the apply service, which has not answered yet.
    Waiting,
    Running,
    Succeeded,
    Failed,
    /// Another run was going on, so this one never started.
    Busy,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Hidden,
    Loading,
    Failed,
    Missing,
    Ready,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TargetChoice {
    pub target: Target,
    pub label: String,
    /// In bytes, `None` when not known.
    pub size: Option<u64>,
    /// The disk it lies on, or the disk itself.
    pub disk: DiskDevice,
}

impl Offer {
    /// The live ISO offers the page, `--boot-repair` (`forced`) too.
    pub const fn of(booted: Booted, forced: Toggle) -> Self {
        match (booted, forced) {
            (Booted::Live, _) => Self::Live,
            (Booted::Installed, Toggle::On) => Self::Test,
            (Booted::Installed, Toggle::Off) => Self::Hidden,
        }
    }
}

impl Facts {
    /// The facts once known, and only on a page that is offered.
    pub const fn known(&self, offer: Offer) -> Option<&RepairFacts> {
        match (offer, self) {
            (Offer::Hidden, _) | (_, Self::NotAsked | Self::Loading | Self::Failed) => None,
            (Offer::Live | Offer::Test, Self::Known(facts)) => Some(facts),
        }
    }
}

impl Progress {
    #[must_use = "returns the new value, the old one stays as it was"]
    pub const fn started(self) -> Self {
        match self {
            Self::Waiting => Self::Running,
            other @ (Self::None | Self::Running | Self::Succeeded | Self::Failed | Self::Busy) => {
                other
            }
        }
    }

    #[must_use = "returns the new value, the old one stays as it was"]
    pub const fn refused(self) -> Self {
        match self {
            Self::Waiting => Self::Busy,
            other @ (Self::None | Self::Running | Self::Succeeded | Self::Failed | Self::Busy) => {
                other
            }
        }
    }

    /// A plan ended. Only the one this page started has an outcome here.
    #[must_use = "returns the new value, the old one stays as it was"]
    pub const fn finished(self, end: PlanEnd) -> Self {
        match (self, end) {
            (Self::Running, PlanEnd::Succeeded) => Self::Succeeded,
            (Self::Running, PlanEnd::Failed) => Self::Failed,
            (other, _) => other,
        }
    }

    /// The outcome taken off the page. A run on its way stays.
    #[must_use = "returns the new value, the old one stays as it was"]
    pub const fn forgotten(self) -> Self {
        match self {
            Self::Waiting | Self::Running => self,
            Self::None | Self::Succeeded | Self::Failed | Self::Busy => Self::None,
        }
    }
}

pub const fn state(offer: Offer, facts: &Facts) -> State {
    match (offer, facts) {
        (Offer::Hidden, _) => State::Hidden,
        (_, Facts::NotAsked | Facts::Loading) => State::Loading,
        (_, Facts::Failed) => State::Failed,
        (_, Facts::Known(known)) if !known.missing.is_empty() => State::Missing,
        (_, Facts::Known(_)) => State::Ready,
    }
}

pub fn system<'facts>(
    facts: &'facts RepairFacts,
    picked: Option<&RepairRoot>,
) -> Option<&'facts System> {
    let systems = &facts.inventory.systems;

    picked
        .and_then(|root| facts.inventory.system(root))
        .or_else(|| systems.iter().find(|system| !system.in_use))
        .or_else(|| systems.first())
}

pub fn targets(facts: &RepairFacts) -> Vec<TargetChoice> {
    let inventory = &facts.inventory;
    match facts.firmware {
        Firmware::Uefi => inventory
            .esps
            .iter()
            .filter(|esp| !esp.in_use)
            .map(esp_choice)
            .collect(),
        Firmware::Bios => inventory
            .disks
            .iter()
            .filter(|disk| !disk.in_use)
            .map(disk_choice)
            .collect(),
    }
}

/// `wanted` as [`targets`] lists it, `None` where it does not.
fn listed(facts: &RepairFacts, wanted: &Target) -> Option<TargetChoice> {
    let inventory = &facts.inventory;
    match (facts.firmware, wanted) {
        (Firmware::Uefi, Target::Esp(device)) => inventory
            .esps
            .iter()
            .find(|esp| !esp.in_use && esp.device == *device)
            .map(esp_choice),
        (Firmware::Bios, Target::Disk(device)) => inventory
            .disks
            .iter()
            .find(|disk| !disk.in_use && disk.device == *device)
            .map(disk_choice),
        (Firmware::Uefi, Target::Disk(_)) | (Firmware::Bios, Target::Esp(_)) => None,
    }
}

fn esp_choice(esp: &Esp) -> TargetChoice {
    TargetChoice {
        target: Target::Esp(esp.device.clone()),
        label: esp.label.clone().into_string(),
        size: esp.size,
        disk: esp.disk.clone(),
    }
}

fn disk_choice(disk: &Disk) -> TargetChoice {
    TargetChoice {
        target: Target::Disk(disk.device.clone()),
        label: disk.model.clone().into_string(),
        size: disk.size,
        disk: disk.device.clone(),
    }
}

fn usual_target(facts: &RepairFacts, system: &System) -> Option<Target> {
    match facts.firmware {
        Firmware::Uefi => facts
            .inventory
            .usual_esp(system)
            .map(|esp| Target::Esp(esp.device.clone())),
        Firmware::Bios => facts
            .inventory
            .usual_disk(system)
            .map(|disk| Target::Disk(disk.device.clone())),
    }
}

pub fn target(
    facts: &RepairFacts,
    picked: Option<&Target>,
    system: Option<&System>,
) -> Option<TargetChoice> {
    picked
        .and_then(|wanted| listed(facts, wanted))
        .or_else(|| listed(facts, &usual_target(facts, system?)?))
}

/// `None` for a system that has only one layout.
pub fn layout(system: &System, picked: Option<RootLayout>) -> Option<RootLayout> {
    system
        .asks_layout()
        .then(|| picked.unwrap_or_else(|| system.usual_layout()))
}
