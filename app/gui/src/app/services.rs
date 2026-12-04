//! What the app takes in from its services each frame: the apply
//! service's reports, the snapshot and what the page services took in.

mod aur_upgrade;
mod orders;

use std::sync::Arc;

use toolbox_core::features::PlanEnd;
use toolbox_core::features::packages::aur::AurNames;
use toolbox_gui_kit::toasts;
use toolbox_plan::StepId;
#[cfg(feature = "testing")]
use toolbox_services::boot_menu::Menu;
#[cfg(feature = "testing")]
use toolbox_services::locks::Locks;
use toolbox_services::unprobed::{Needs, UnprobedReads, joined};
use toolbox_state::Snapshot;
use toolbox_state::accounts::AccountLockFlags;
use toolbox_state::boot::{BootLoader, CurrentLoader};
use toolbox_system::Notification;

use super::App;
use crate::apply::{ApplyCommand, Report};
use crate::console::StepState;
use crate::i18n;
use crate::page_service::Services;
use crate::pages::LastPlan;
use crate::shell::HoldReason;

/// The program output one frame feeds to the Console's terminal. A
/// program that prints faster than that still leaves the window usable.
const REPORT_BUDGET: usize = 128 * 1024;

impl App {
    /// A bubble only while the user looks elsewhere. The Console says the
    /// same to a user who watches.
    fn notify_finished(&self, ctx: &egui::Context, end: PlanEnd) {
        let Some(notifier) = &self.notifier else {
            return;
        };

        if ctx.input(looked_at) {
            return;
        }

        let (summary, body) = match end {
            PlanEnd::Succeeded => ("notify-applied", "notify-applied-body"),
            PlanEnd::Failed => ("notify-failed", "notify-failed-body"),
        };

        notifier.show(Notification {
            summary: i18n::text(ctx, summary).into_owned(),
            body: i18n::text(ctx, body).into_owned(),
        });
    }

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
            let finished = match report {
                Report::PlanStarted { plan, steps: _ } => {
                    self.services_plan_started(ctx, plan);
                    None
                }
                Report::Busy { plan } => {
                    self.services_plan_refused(ctx, plan);
                    None
                }
                Report::Step(_) | Report::Problem(_) | Report::CancelWaits => None,
                Report::PlanFinished { plan: _, succeeded } => {
                    let end = PlanEnd::of(succeeded);
                    self.plan_finished(ctx, end);
                    Some(end)
                }
            };

            let cut = self.console.review_cut();
            self.console.take(report);
            if self.console.review_cut() && !cut {
                self.send_apply(ApplyCommand::Cancel);
            }

            // The ending reads the steps the finished report closed.
            if let Some(end) = finished {
                self.plans.finished += 1;
                self.plans.last = Some(LastPlan {
                    end,
                    ending: self.console.ending(self.mode),
                });
            }
        }

        // Answers to the program's own queries, such as the cursor position.
        let replies = self.console.terminal_mut().take_replies();
        if !replies.is_empty() {
            self.send_apply(ApplyCommand::Input(replies));
        }
    }

    /// Every part learns that a plan ended, and the system is read again.
    fn plan_finished(&mut self, ctx: &egui::Context, end: PlanEnd) {
        // A dry run skips every step, so nothing it planned counts as done
        // and no change learns that it failed.
        let steps = self.console.steps();
        let ended = |id: StepId, well: fn(&StepState) -> bool| {
            steps.iter().any(|step| step.id == id && well(&step.state))
        };

        let ended_well = |id: StepId| {
            ended(id, |state| {
                matches!(state, StepState::Succeeded | StepState::Skipped)
            })
        };

        let well: &dyn Fn(StepId) -> bool = &ended_well;

        self.queue.plan_finished(
            |id| ended(id, |state| *state == StepState::Succeeded),
            (!self.mode.is_dry_run()).then_some(well),
        );

        self.services_plan_finished(ctx, end);
        self.close_after_run(ctx);

        self.notify_finished(ctx, end);
        self.toast_finished(ctx, end);

        // A failed plan may have done part of its work too.
        self.read_system();
    }

    /// Reads the system again when the window comes back to the front, for
    /// changes made outside the app meanwhile, and lets the queue meet each
    /// new snapshot once.
    pub(super) fn take_reading(&mut self, ctx: &egui::Context) {
        let focused = ctx.input(looked_at);
        if focused && !self.focused {
            self.read_system();
        }

        self.focused = focused;

        let Some(snapshot) = self.snapshot.as_mut() else {
            return;
        };

        let Some(reading) = snapshot.changed() else {
            return;
        };

        let fresh = reading.latest().is_some_and(|probed| {
            self.reading
                .latest()
                .is_none_or(|old| !Arc::ptr_eq(old, probed))
        });

        self.reading = reading;
        self.combine();
        if fresh {
            self.queue.meet(&self.seen);

            // An apply may have changed what /etc/skel holds.
            self.services.maintenance.restock();
        }
    }

    pub(super) fn first_read(&self) -> bool {
        self.snapshot.is_some() && self.reading.get().is_none()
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

    /// Why Apply waits. A guard that has not
    /// checked a restored change fails closed. A read that failed says
    /// so, as the Changes popover then offers to read it again. A queued
    /// AUR build without its build order holds Apply until it is taken out.
    pub(super) fn apply_held(&self) -> Option<HoldReason> {
        if self.console.running() {
            return Some(HoldReason::Running);
        }

        if self.first_read() {
            return Some(HoldReason::FirstRead);
        }

        if self.services.packages.reading_orders() {
            return Some(HoldReason::Reading);
        }

        self.queue
            .holding()
            .next()
            .map(|guard| {
                HoldReason::Guard(guard.hold(
                    self.services.users.locks().read_state(),
                    self.services.packages.aur().read_state(),
                ))
            })
            .or_else(|| self.queue.ready().is_err().then_some(HoldReason::Orders))
    }

    /// No probe reads the lock flags, the AUR's names or the loader's
    /// settings, so a restored change that waits for them would wait until
    /// its page is opened.
    fn read_held_parts(&mut self) {
        let needs = Needs::of(self.queue.changes(), self.queue.holding());
        if needs.locks {
            self.services.users.open();
        }

        if needs.aur {
            self.services.packages.open_aur();
        }

        if needs.loader {
            let sdboot = self.seen.part::<BootLoader>() == Some(&BootLoader::SystemdBoot);
            self.services.boot.open(sdboot);
        }
    }

    pub(super) fn read_system(&self) {
        if let Some(snapshot) = &self.snapshot {
            snapshot.refresh();
        }
    }

    /// The latest snapshot joined by [`Self::combine`], or an empty one
    /// before the first read.
    pub(super) fn current_snapshot(&self) -> Arc<Snapshot> {
        Arc::clone(&self.seen)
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
        self.take_freed_queue();
        self.take_orders(ctx);
        self.take_aur_upgrade();
        self.take_output_share(ctx);
        self.read_held_parts();
        self.ask_orders(ctx);

        // The writer logged why, the toast says that a restart loses it.
        if let Some(not_kept) = self.queue.not_kept() {
            let cause = not_kept.to_string();
            let cause = [("cause", i18n::Arg::from(&cause))];
            let text = i18n::text_with(ctx, "toast-queue-not-saved", &cause);
            self.toasts.add(toasts::Kind::Error, text);
        }
    }

    /// A run ended while the Console was hidden, so nothing on screen says
    /// how it went.
    fn toast_finished(&mut self, ctx: &egui::Context, end: PlanEnd) {
        if self.state.console_open {
            return;
        }

        let (kind, id) = match end {
            PlanEnd::Succeeded => (toasts::Kind::Info, "toast-plan-succeeded"),
            PlanEnd::Failed => (toasts::Kind::Error, "toast-plan-failed"),
        };

        self.toasts.add(kind, i18n::text(ctx, id));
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
        self.0
            .boot
            .menu()
            .sdboot()
            .map(|menu| CurrentLoader(menu.settings.clone()))
    }
}

/// While the window is hidden eframe runs no pass, so `input.focused`
/// stays that of the last shown frame. The raw input and the viewport are
/// current.
pub(super) fn looked_at(input: &egui::InputState) -> bool {
    input.raw.focused && toolbox_gui_kit::motion::window_in_sight(input)
}
