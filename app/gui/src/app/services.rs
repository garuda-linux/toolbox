//! What the app takes in from its services each frame: the apply
//! service's reports, the snapshot and what the page services took in.

mod aur_upgrade;
mod finished;
mod orders;

use std::sync::Arc;

use toolbox_core::StepEnd;
use toolbox_core::features::packages::aur::AurNames;
use toolbox_core::features::{PlanEnd, ReadStates, missing, users};
use toolbox_gui_kit::toasts;
use toolbox_plan::StepId;
#[cfg(feature = "testing")]
use toolbox_services::boot_menu::Menu;
#[cfg(feature = "testing")]
use toolbox_services::locks::Locks;
use toolbox_services::unprobed::{Needs, UnprobedReads, joined};
use toolbox_state::accounts::AccountLockFlags;
use toolbox_state::boot::{BootLoader, CurrentLoader};

pub(in crate::app) use self::orders::{Holds, HoldsKey};
use super::App;
use crate::apply::{ApplyCommand, Report};
use crate::console::StepState;
use crate::i18n;
use crate::page_service::Services;
use crate::pages::{LastPlan, Running};
use crate::reader::fresh;
use crate::shell::HoldReason;
use crate::snapshot::SnapshotRead;

/// The program output one frame feeds to the Console's terminal. A
/// program that prints faster than that still leaves the window usable.
const REPORT_BUDGET: usize = 128 * 1024;

impl App {
    pub(super) fn take_reports(&mut self, ctx: &egui::Context) {
        let (reports, more) = self
            .apply
            .as_ref()
            .map(|apply| apply.reports_within(REPORT_BUDGET))
            .unwrap_or_default();

        if more {
            ctx.request_repaint();
        }

        for report in reports {
            // The queue learns what the run did from the read after it, so
            // the run shows as ended with that read.
            let ended = matches!(report, Report::PlanFinished { succeeded: _ });

            if ended && self.settles() {
                self.console.settle(report);
            } else {
                self.take_report(ctx, report);
            }

            // Also after a write to a file of the user's own, which some
            // probe may show.
            if ended && !self.mode.is_dry_run() {
                self.read_system();
            }
        }

        // Answers to the program's own queries, such as the cursor position.
        let replies = self.console.terminal_mut().take_replies();
        if !replies.is_empty() {
            self.send_apply(ApplyCommand::Input(replies));
        }
    }

    /// A dry run changes nothing to read, and without a reader no read comes.
    const fn settles(&self) -> bool {
        self.snapshot.is_some() && !self.mode.is_dry_run() && self.console.changes_system()
    }

    fn take_report(&mut self, ctx: &egui::Context, report: Report) {
        let finished = match report {
            Report::PlanStarted { plan, steps: _ } => {
                self.services_plan_started(ctx, plan);
                None
            }
            Report::Busy { plan } => {
                self.services_plan_refused(ctx, plan);
                None
            }
            // Nothing else on screen tells of it.
            Report::CutOff => {
                self.state.console_open = true;
                None
            }
            Report::Step(_) | Report::Problem(_) | Report::OthersEnded | Report::CancelWaits => {
                None
            }
            Report::PlanFinished { succeeded } => Some(succeeded),
        };

        let cut = self.console.review_cut();
        self.console.take(report);
        self.plans.running = Running::of(self.console.run_name());
        if self.console.review_cut() && !cut {
            self.send_apply(ApplyCommand::Cancel);
        }

        // Whether the run was stopped and its ending read the steps the
        // finished report closed.
        if let Some(succeeded) = finished {
            let end = if self.console.stopped() {
                PlanEnd::Stopped
            } else {
                PlanEnd::of(succeeded)
            };

            self.plan_finished(ctx, end);
            self.plans.finished += 1;
            self.plans.last = Some(LastPlan {
                end,
                ending: self.console.ending(self.mode),
            });
            self.tell_finished(ctx, end);
        }
    }

    /// Every part learns that a plan ended.
    fn plan_finished(&mut self, ctx: &egui::Context, end: PlanEnd) {
        // A dry run skips every step, so nothing it planned counts as done
        // and no change learns that it failed.
        let steps = self.console.steps();
        let state = |id: StepId| {
            let row = steps.iter().find(|step| step.id == id);
            row.map(|step| step.state)
        };

        let step_end = |id: StepId| match state(id) {
            Some(StepState::Succeeded | StepState::Skipped) => StepEnd::Well,
            Some(StepState::Running | StepState::Cancelled | StepState::Failed(_)) => {
                StepEnd::Badly
            }
            Some(StepState::Waiting | StepState::NotRun) | None => StepEnd::NeverRan,
        };

        let told: &dyn Fn(StepId) -> StepEnd = &step_end;

        self.queue
            .plan_finished((!self.mode.is_dry_run()).then_some(told));

        self.services_plan_finished(ctx, end);
        self.close_after_run(ctx);
    }

    /// Reads the system again when the window comes back to the front or
    /// a watched file changed, for changes made outside the app meanwhile,
    /// and lets the queue meet each new snapshot once.
    pub(super) fn take_reading(&mut self, ctx: &egui::Context) {
        let focused = ctx.input(looked_at);
        let files_changed = self
            .system_files
            .as_mut()
            .is_some_and(|files| fresh(files).is_some());

        // A run reads the system at its end, and one between its steps
        // could settle it with a state that is not its last.
        if (focused && !self.focused) || (files_changed && !self.console.running()) {
            self.read_system();
        }

        self.focused = focused;

        let Some(snapshot) = self.snapshot.as_mut() else {
            return;
        };

        let Some(reading) = snapshot.changed() else {
            return;
        };

        let is_new = reading.latest().is_some_and(|probed| {
            self.reading
                .latest()
                .is_none_or(|old| !Arc::ptr_eq(old, probed))
        });

        self.reading = reading;
        self.combine();
        if !self.reading.is_loading()
            && let Some(end) = self.console.settled()
        {
            self.take_report(ctx, end);
        }

        if is_new {
            if core::mem::take(&mut self.overtaken) {
                self.read_system();
            } else {
                self.meet_queue(ctx);
            }

            // An apply may have changed what /etc/skel holds.
            self.services.maintenance.restock();
        }
    }

    pub(super) fn first_read(&self) -> bool {
        self.snapshot.is_some() && self.reading.get().is_none()
    }

    /// Apply's wait for the first read of the system, which after a failed
    /// one says so, as no other read comes by itself.
    pub(super) fn first_read_hold(&self) -> Option<HoldReason> {
        self.first_read().then(|| {
            if SnapshotRead::of(&self.reading) == SnapshotRead::FirstFailed {
                HoldReason::FirstReadFailed
            } else {
                HoldReason::FirstRead
            }
        })
    }

    /// Whether the first read of the system has not ended yet.
    #[cfg(feature = "testing")]
    pub fn awaits_first_read(&self) -> bool {
        self.first_read()
    }

    /// Whether the first read or a read a page asked for has not ended
    /// yet, so a picture taken now would show it loading.
    #[cfg(feature = "testing")]
    pub fn awaits_reads(&self) -> bool {
        let services = &self.services;
        self.first_read()
            || services.home.awaits()
            || services.kernels.awaits()
            || services.units.awaits()
            || *services.boot.menu() == Menu::Loading
            || *services.users.locks() == Locks::Loading
    }

    /// Why Apply waits. A guard that has not checked a restored change
    /// fails closed. A read that failed says so, as the Changes popover
    /// then offers to read it again. A queued AUR build without its build
    /// order holds Apply until it is taken out.
    pub(super) fn apply_held(&self) -> Option<HoldReason> {
        if self.console.running() {
            return Some(match Running::of(self.console.run_name()) {
                Running::Changes => HoldReason::Running,
                Running::Test | Running::Log | Running::Editor => HoldReason::OtherRun,
            });
        }

        if let Some(first) = self.first_read_hold() {
            return Some(first);
        }

        if self.services.packages.reading_orders() {
            return Some(HoldReason::Reading);
        }

        self.queue
            .holding()
            .next()
            .map(|guard| HoldReason::Guard(guard.hold(self.read_states())))
            .or_else(|| self.queue.ready().is_err().then_some(HoldReason::Orders))
    }

    pub(super) fn read_states(&self) -> ReadStates {
        ReadStates {
            accounts: users::read_state(&self.seen),
            locks: self.services.users.locks().read_state(),
            aur: self.services.packages.aur().read_state(),
            system: missing::read_state(&self.seen),
        }
    }

    /// No probe reads the lock flags, the AUR's names or the loader's
    /// settings, so a restored change or one from a command that waits for
    /// them would wait until its page is opened. The AUR's names are read for
    /// it even while the user keeps the AUR off.
    fn read_held_parts(&mut self) {
        let needs = Needs::of(self.queue.changes(), self.queue.holding());
        if needs.locks {
            self.services.users.open();
        }

        if needs.aur {
            self.services.packages.open_aur();
        }

        if needs.loader {
            let sdboot = BootLoader::is_sdboot(&self.seen);
            self.services.boot.open(sdboot);
        }
    }

    /// Home's facts are read along, as Maintenance rests a clean-up they
    /// find nothing for.
    pub(super) fn read_system(&self) {
        if let Some(snapshot) = &self.snapshot {
            snapshot.refresh();
        }

        self.queue.look();
        self.services.home.refresh_facts();
    }

    /// Joins the probed snapshot, the lock flags, the AUR's names and the
    /// settings of systemd-boot. A page keeps the snapshot it was handed,
    /// so this makes a new one.
    pub(super) fn combine(&mut self) {
        let probed = self
            .reading
            .get()
            .map_or_else(Arc::default, |probed| Arc::clone(&probed.snapshot));

        let reads = PageReads(&self.services);
        self.seen = joined(&probed, Needs::ALL, &reads).map_or(probed, Arc::new);
    }

    pub(super) fn take_services(&mut self, ctx: &egui::Context) {
        self.take_page_services(ctx);
        if let Some(older) = self.services.units.older_file() {
            self.console.set_older_file(older);
        }

        self.take_freed_queue(ctx);
        self.take_outside_edits(ctx);
        self.try_held_plan(ctx);
        self.take_orders(ctx);
        self.take_aur_upgrade();
        self.take_output_share(ctx);
        self.read_held_parts();
        self.tell_gone_users(ctx);
        self.ask_orders(ctx);

        // The writer logged why, the toast says that a restart loses it.
        if let Some(not_kept) = self.queue.not_kept() {
            let cause = not_kept.to_string();
            let cause = [("cause", i18n::Arg::from(&cause))];
            let text = i18n::text_with(ctx, "toast-queue-not-saved", &cause);
            self.toasts.add(toasts::Kind::Error, text);
        }
    }
}

/// What the pages' services read last. Every read is cached, so the window
/// joins them all.
struct PageReads<'a>(&'a Services);

impl UnprobedReads for PageReads<'_> {
    fn locks(&self) -> Option<AccountLockFlags> {
        self.0.users.flags()
    }

    fn aur_names(&self) -> Option<Arc<AurNames>> {
        self.0.packages.aur_names().cloned()
    }

    fn loader(&self) -> Option<CurrentLoader> {
        self.0.boot.loader()
    }
}

/// While the window is hidden eframe runs no pass, so `input.focused`
/// stays that of the last shown frame. The raw input and the viewport are
/// current.
pub(super) fn looked_at(input: &egui::InputState) -> bool {
    input.raw.focused && toolbox_gui_kit::motion::window_in_sight(input)
}
