//! The build orders of the queued AUR builds, read off the frame. Apply
//! waits for a fresh read of every order, then plans and sends at once.

use std::borrow::Cow;
use std::sync::Arc;

use fluent_templates::LanguageIdentifier;
use toolbox_core::domains::{AurPackages, AurWish, waiting_orders};
use toolbox_core::features::ReadStates;
use toolbox_core::features::packages::aur::{needing_orders, route_refusal};
use toolbox_core::features::services::Answer;
use toolbox_gui_kit::toasts;
use toolbox_plan::PackageName;
use toolbox_services::aur_orders::{Ask, route_text_id};
use toolbox_state::aur::RouteKind;

use crate::app::App;
use crate::app::apply_wait::{ApplyWait, Focus};
use crate::i18n::{self, Arg};
use crate::packages::Landing;
use crate::page_service::{Owner, Run};
use crate::pages::Running;
use crate::queue::Looked;
use crate::shell::{BuildNote, Hold, HoldReason, focus_console_on_open};

/// Why Apply waits and what each queued AUR build shows.
pub(in crate::app) type Holds = (Option<Hold>, Vec<(PackageName, BuildNote)>);

/// Everything [`App::holds`] is made of. The snapshot counts by the route's
/// refusal and by whether the accounts were read, all they read of it.
#[derive(Debug, PartialEq)]
pub(in crate::app) struct HoldsKey {
    queue: u64,
    missing: u64,
    route: Option<RouteKind>,
    reads: ReadStates,
    reading: bool,
    first_read: Option<HoldReason>,
    running: Option<Running>,
    language: LanguageIdentifier,
}

impl App {
    /// Asks for the build orders the queue needs. An apply that waits for a
    /// fresh read asks for every build, and sends its plan when that
    /// landed or runs nothing when no read can start.
    pub(in crate::app) fn ask_orders(&mut self, ctx: &egui::Context) {
        if self.first_read() {
            return;
        }

        let forced = self.apply_wait.for_orders();
        let ask = if forced { Ask::Every } else { Ask::Waiting };
        let packages = &mut self.services.packages;
        let started = packages.ask_orders(self.queue.changes(), &self.seen, ask);

        if forced && !started && !packages.reading_orders() {
            self.run_queue_plan(ctx, Focus::Left, Answer::Missing);
        }
    }

    /// Applies a read of build orders that landed. An apply that waited for
    /// it sends its plan in this same pass, unless the queue changed since
    /// the apply was clicked.
    pub(in crate::app) fn take_orders(&mut self, ctx: &egui::Context) {
        let packages = &mut self.services.packages;
        let Some(landing) = packages.take_orders() else {
            return;
        };

        let failed = matches!(landing, Landing::Failed);
        let before = self.queue.revision();
        let asked = self.queue.edit(&self.seen, |changes, snapshot| {
            packages.land_orders(changes, snapshot, landing)
        });

        for name in packages.take_dropped_builds() {
            let name = Arg::from(name.as_str());
            let dropped = i18n::text_with(ctx, "aur-dropped", &[("name", name)]);
            self.toasts.add(toasts::Kind::Error, dropped);
        }

        let read = asked.filter(|_| !failed);
        let after = self.queue.revision();
        if self.apply_wait.landed(read, before, after) {
            self.run_queue_plan(ctx, Focus::Left, Answer::Missing);
        }
    }

    /// Apply in the queue's window: a queue with AUR builds reads their
    /// orders first, a queue without them runs at once.
    pub(in crate::app) fn apply_queue(&mut self, ctx: &egui::Context) {
        if self.first_read()
            || self.console.running()
            || self.apply_wait.for_orders()
            || matches!(self.look_at_queue(ctx), Looked::Applied | Looked::Changed)
        {
            return;
        }

        if needing_orders(self.queue.changes()).is_empty() {
            self.run_queue_plan(ctx, Focus::Taken, Answer::Missing);
            return;
        }

        self.apply_wait = ApplyWait::Orders {
            revision: self.queue.revision(),
        };
        self.ask_orders(ctx);
    }

    /// Plans the queue and runs the plan, which ends the wait for it. No
    /// plan runs when the queue refuses or is empty, or a `queue apply`
    /// started since the click. While the queue's file is written, the plan
    /// waits for [`Self::try_held_plan`]. A plan that stops what the session
    /// lives on waits for [`Self::ask_before_apply`].
    pub(in crate::app) fn run_queue_plan(
        &mut self,
        ctx: &egui::Context,
        focus: Focus,
        answer: Answer,
    ) {
        self.apply_wait = ApplyWait::None;
        if self.console.running() {
            return;
        }

        match self.look_at_queue(ctx) {
            Looked::Same => {}
            Looked::Applied | Looked::Changed => return,
            Looked::Busy => {
                self.apply_wait = ApplyWait::File {
                    revision: self.queue.revision(),
                    focus,
                    answer,
                };
                ctx.request_repaint();
                return;
            }
        }

        let Ok(unasked) = self.queue.plan() else {
            return;
        };

        let Some(plan) = unasked.agreed(answer) else {
            self.apply_wait = ApplyWait::Question {
                revision: self.queue.revision(),
                focus,
            };
            return;
        };

        if plan.is_empty() {
            return;
        }

        let marked = self.queue.sent(&plan, self.mode);
        let sent = self.run_marked(ctx, Run::in_console(plan, Owner::Queue), marked);
        if sent && focus == Focus::Taken {
            focus_console_on_open(ctx);
        }
    }

    /// Tries the plan again that found the queue's file being written.
    pub(in crate::app) fn try_held_plan(&mut self, ctx: &egui::Context) {
        if let Some((focus, answer)) = self.apply_wait.file_again(self.queue.revision()) {
            self.run_queue_plan(ctx, focus, answer);
        }
    }

    /// A waiting Apply is dropped once the popover closed, by Review, Escape
    /// or a click beside it. The Apply that was clicked from the footer
    /// with the popover shut is kept.
    pub(in crate::app) const fn drop_dismissed_apply(&mut self) {
        if self.changes_ui.take_dismissed() {
            self.apply_wait = ApplyWait::None;
        }
    }

    /// Why Apply waits, as a sentence that names the packages, and what each
    /// queued AUR build shows in the popover. Built again only when what
    /// they are made of changed, as the window asks every frame.
    pub(in crate::app) fn holds(&mut self, ctx: &egui::Context) -> Arc<Holds> {
        let key = self.holds_key(ctx);
        let mut cache = core::mem::take(&mut self.holds);
        let holds = cache.get(&[], key, || {
            let hold = self.apply_held().map(|reason| self.hold_of(ctx, reason));
            (hold, self.build_notes())
        });

        self.holds = cache;
        holds
    }

    fn holds_key(&self, ctx: &egui::Context) -> HoldsKey {
        let packages = &self.services.packages;

        HoldsKey {
            queue: self.queue.revision(),
            missing: packages.order_missing_revision(),
            route: route_refusal(&self.seen),
            reads: self.read_states(),
            reading: packages.reading_orders(),
            first_read: self.first_read_hold(),
            running: self.console.running().then_some(self.plans.running),
            language: i18n::language(ctx),
        }
    }

    fn hold_of(&self, ctx: &egui::Context, reason: HoldReason) -> Hold {
        let id = reason.text_id();
        let text = match reason {
            HoldReason::Reading => {
                let names = self.queued_names();
                i18n::text_with(ctx, id, &[("names", Arg::from(names.as_str()))])
            }
            HoldReason::Orders => {
                let why = self.order_reason(ctx);
                i18n::text_with(ctx, id, &[("reason", Arg::from(&*why))])
            }
            HoldReason::Running
            | HoldReason::OtherRun
            | HoldReason::FirstRead
            | HoldReason::FirstReadFailed
            | HoldReason::Guard(_) => i18n::text(ctx, id),
        };

        Hold {
            reason,
            text: text.into_owned(),
        }
    }

    /// The names of the queued AUR builds, comma separated.
    fn queued_names(&self) -> String {
        toolbox_text::joined(&needing_orders(self.queue.changes()))
    }

    /// Why the first build waits for its order: the reason of a read that
    /// failed, or the name of a build no read has answered yet.
    fn order_reason(&self, ctx: &egui::Context) -> Cow<'static, str> {
        if let Some((name, reason)) = self.services.packages.order_missing().first() {
            return i18n::text_with(ctx, reason.text_id(), &[("name", Arg::from(name.as_str()))]);
        }

        let waiting = waiting_orders(self.queue.changes());
        let name = waiting.first().map(PackageName::as_str).unwrap_or_default();

        i18n::text_with(
            ctx,
            "changes-wait-order-unknown",
            &[("name", Arg::from(name))],
        )
    }

    fn build_notes(&self) -> Vec<(PackageName, BuildNote)> {
        let packages = &self.services.packages;
        let route = route_refusal(&self.seen).map_or("aur-route-other", route_text_id);

        self.queue
            .changes()
            .queued::<AurPackages>()
            .into_iter()
            .map(|(name, wish)| {
                let missing = packages
                    .order_missing()
                    .iter()
                    .find(|(missing, _)| *missing == name)
                    .map(|(_, reason)| reason.text_id());

                let note = match wish {
                    AurWish::Paru => BuildNote::Old(route),
                    AurWish::Waiting if packages.reading_orders() => BuildNote::Reading,
                    AurWish::Waiting => missing.map_or(BuildNote::Waiting, BuildNote::Unread),
                    AurWish::Built(order) => BuildNote::Ready(order.outline()),
                };

                (name.clone(), note)
            })
            .collect()
    }
}
