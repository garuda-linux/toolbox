//! The Boot repair page's own state: whether the page is offered, what
//! the read of the disks answered, and how the repair it started went.
//!
//! The page exists only on the live ISO, or with `--boot-repair` for
//! testing. A hidden page reads nothing. Core's [`page`] decides every
//! state and every pick.

#[cfg(test)]
mod tests;

use std::fmt;
use std::sync::Arc;

use tokio::runtime::Handle;
use toolbox_core::ChangeSet;
use toolbox_core::features::PlanEnd;
use toolbox_core::features::bootrepair::page::{Booted, Facts, Offer, Progress};
use toolbox_core::features::bootrepair::{Refusal, Target, Wish, plan_regenerate, plan_reinstall};
use toolbox_plan::{Plan, Toggle};
use toolbox_state::Snapshot;
use toolbox_state::bootrepair::RepairFacts;
use toolbox_system::{Host, ProbeError, RepairSource, SourceError};

use crate::command::{AppCommand, BootRepairCommand};
use crate::lane::Asked;
use crate::page::PageId;
use crate::page_service::{self, Handled, Owner, PageService, Run, answers};
use crate::refused::{AnySlot, Refused, Slot};

type Answer = Result<RepairFacts, ProbeError>;

pub struct BootRepairSetup {
    pub runtime: Handle,
    pub source: Arc<dyn RepairSource>,
    /// `--boot-repair` was given: the page shows on an installed system.
    pub forced: Toggle,
}

/// The texts of Boot Repair name nothing.
pub type RepairRefusal = Refused<Refusal, ()>;

#[derive(Debug)]
pub struct BootRepair {
    forced: Toggle,
    offer: Offer,
    facts: Facts,
    progress: Progress,
    refusal: Slot<RepairRefusal>,
    /// `None` in tests that need no reads.
    reads: Option<Asked<Answer>>,
}

impl fmt::Debug for BootRepairSetup {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("BootRepairSetup")
            .field("forced", &self.forced)
            .finish_non_exhaustive()
    }
}

/// Without `--boot-repair` and before the first read.
impl Default for BootRepair {
    fn default() -> Self {
        Self {
            forced: Toggle::Off,
            offer: Offer::default(),
            facts: Facts::default(),
            progress: Progress::default(),
            refusal: Slot::default(),
            reads: None,
        }
    }
}

impl BootRepair {
    /// Whether the disks are read.
    pub fn reading(&self) -> bool {
        self.reads.as_ref().is_some_and(Asked::running)
    }

    pub const fn refusal(&self) -> Option<&RepairRefusal> {
        self.refusal.get()
    }

    /// A refused repair stays on the page until dismissed or the next
    /// one starts.
    pub fn set_refusal(&mut self, refusal: Option<Refusal>) {
        self.refusal
            .set(refusal.map(|refusal| Refused::new(refusal, ())));
    }

    pub fn new(setup: Option<BootRepairSetup>, ctx: egui::Context) -> Self {
        let Some(setup) = setup else {
            return Self::default();
        };

        let mut state = Self {
            forced: setup.forced,
            reads: Some(Asked::new(
                setup.runtime,
                crate::waking::repaint(ctx),
                move |lane| {
                    let source = Arc::clone(&setup.source);
                    lane.blocking(
                        (),
                        move || source.facts(),
                        |answer| answer.unwrap_or(Err(ProbeError::Failed(SourceError::Panicked))),
                    );
                },
            )),
            ..Self::default()
        };

        state.see_live(Booted::Installed);
        state
    }

    pub const fn offer(&self) -> Offer {
        self.offer
    }

    pub const fn facts(&self) -> &Facts {
        &self.facts
    }

    pub const fn progress(&self) -> Progress {
        self.progress
    }

    pub const fn offered(&self) -> bool {
        !matches!(self.offer, Offer::Hidden)
    }

    /// It may come after the start, so the offer is worked out again on every look.
    pub const fn see_live(&mut self, booted: Booted) {
        self.offer = Offer::of(booted, self.forced);
    }

    pub fn open(&mut self) {
        if self.facts == Facts::NotAsked {
            self.read();
        }
    }

    pub fn refresh(&mut self) {
        self.read();
    }

    pub const fn started(&mut self) {
        self.progress = Progress::Waiting;
    }

    pub const fn forget(&mut self) {
        self.progress = self.progress.forgotten();
    }

    /// The plan of a repair, from what the page last read.
    fn repair(&self, wish: Wish, target: Option<&Target>) -> Result<Plan, Refusal> {
        if self.offer == Offer::Hidden {
            return Err(Refusal::NotOffered);
        }

        let facts = self.facts.known(self.offer).ok_or(Refusal::Unavailable)?;
        let (plan, what) = match target {
            Some(target) => (plan_reinstall(facts, wish, target)?, "installing GRUB"),
            None => (plan_regenerate(facts, wish)?, "generating a boot menu"),
        };

        tracing::info!("boot repair: {what}");
        Ok(plan)
    }

    /// A hidden page reads nothing.
    fn read(&mut self) {
        if self.offer == Offer::Hidden {
            return;
        }

        let Some(reads) = &mut self.reads else {
            return;
        };

        if !reads.read() {
            return;
        }

        if !matches!(self.facts, Facts::Known(_)) {
            self.facts = Facts::Loading;
        }
    }
}

impl PageService for BootRepair {
    fn refusal_slot(&mut self) -> Option<(PageId, &mut dyn AnySlot)> {
        Some((PageId::BootRepair, &mut self.refusal))
    }

    /// The live ISO may show up after the start, so the offer is worked
    /// out again on every frame. The sidebar hears only of a change, App
    /// tells it the first offer.
    fn take(&mut self, page: PageId, snapshot: &Snapshot) -> Vec<AppCommand> {
        let live = snapshot.part::<Host>().is_some_and(|host| host.live_iso);
        let before = self.offered();
        self.see_live(Booted::of_live(live));
        let offered = self.offered();
        let leave = (page == PageId::BootRepair && !offered)
            .then_some(page_service::Answer::ShowPage(PageId::Home));

        if page == PageId::BootRepair && offered {
            self.open();
        }

        if let Some(answer) = self.reads.as_mut().and_then(Asked::take) {
            self.facts = match answer {
                Ok(facts) => Facts::Known(facts),
                Err(error) => {
                    tracing::error!("the disks cannot be read: {error}");
                    Facts::Failed
                }
            };
        }

        let changed = (offered != before).then_some(page_service::Answer::OfferBootRepair(offered));

        answers(changed.into_iter().chain(leave))
    }

    fn plan_started(&mut self) -> Vec<AppCommand> {
        self.progress = self.progress.started();
        Vec::new()
    }

    fn plan_refused(&mut self) -> Vec<AppCommand> {
        self.progress = self.progress.refused();
        Vec::new()
    }

    /// A plan ended. The repair of this page changes what the disks hold
    /// and may have left something unlocked after a failure, so the page
    /// reads them again.
    fn plan_finished(&mut self, end: PlanEnd) -> Vec<AppCommand> {
        if self.progress == Progress::Running {
            self.progress = self.progress.finished(end);
            self.read();
        }

        Vec::new()
    }

    fn handle(
        &mut self,
        command: &AppCommand,
        _changes: &ChangeSet,
        _snapshot: &Snapshot,
    ) -> Handled {
        let AppCommand::BootRepair(command) = command else {
            return Handled::Passed;
        };

        match command {
            BootRepairCommand::Refresh => self.refresh(),
            BootRepairCommand::Forget => self.forget(),
            BootRepairCommand::ShowConsole => {
                return Handled::answer(page_service::Answer::ShowConsole);
            }
            BootRepairCommand::Repair {
                system,
                layout,
                passphrase,
                target,
            } => {
                let wish = Wish {
                    system: system.clone(),
                    layout: *layout,
                    passphrase: passphrase.clone(),
                };

                match self.repair(wish, target.as_ref()) {
                    Ok(plan) => {
                        self.set_refusal(None);
                        self.started();
                        let run = Run::in_console(plan, Owner::BootRepair);
                        return Handled::answer(page_service::Answer::Run(run));
                    }
                    Err(refusal) => self.set_refusal(Some(refusal)),
                }
            }
        }

        Handled::taken()
    }
}

#[cfg(any(test, feature = "testing"))]
impl BootRepair {
    pub fn showing(offer: Offer, facts: Facts, progress: Progress) -> Self {
        Self {
            forced: Toggle::from_on(offer == Offer::Test),
            offer,
            facts,
            progress,
            ..Self::default()
        }
    }
}
