//! What App does for the page services, which know nothing of it.

use std::sync::Arc;

use toolbox_core::features::boot::edit::Edit;
use toolbox_core::features::{PlanEnd, together};
use toolbox_core::{ChangeSet, ChangeView};
use toolbox_gui_kit::toasts;
use toolbox_state::Snapshot;

use super::App;
use crate::apply::{ApplyCommand, PlanId};
use crate::catalogs::Catalogs;
use crate::command::AppCommand;
use crate::i18n::Arg;
use crate::page_service::{Answer, Handled, Owner, PageService, PlanOwner};
use crate::queue::Queue;
use crate::{i18n, page_ui};

impl App {
    pub(super) fn answer(&mut self, ctx: &egui::Context, answer: Answer) {
        match answer {
            Answer::Run(run) => {
                self.run_owned(ctx, run);
            }
            Answer::CancelRun => self.send_apply(ApplyCommand::Cancel),
            Answer::Recombine => {
                self.combine();
                self.meet_queue(ctx);
            }
            Answer::EditBoot(edit) => self.edit_boot(ctx, edit),
            Answer::ShowConsole => self.state.console_open = true,
            Answer::CloseConsole => self.state.console_open = false,
            Answer::Copy { text, toast } => {
                if self.prefs.setup.settings.diagnostics.copy_to_clipboard {
                    ctx.copy_text(text.0);

                    self.toasts.add(toasts::Kind::Info, i18n::text(ctx, toast));
                }
            }
            Answer::OfferBootRepair(offered) => page_ui::offer_boot_repair(ctx, offered),
            Answer::ShowPage(page) => self.navigate(ctx, page),
        }
    }

    /// A file the Boot options page's chooser picked, which comes back as
    /// an answer of its service.
    fn edit_boot(&mut self, ctx: &egui::Context, change: Edit) {
        let handled = self
            .services
            .boot
            .edit(change, self.queue.changes(), &self.seen);

        self.take_handled(ctx, handled);
    }

    /// Offers `command` to every page service before App. Each click's
    /// edit is taken at once, so the next command of this frame sees it.
    /// Returns whether a service took the command, so App leaves it, and
    /// what the services ask for next.
    pub(super) fn hand_to_services(
        &mut self,
        ctx: &egui::Context,
        command: &AppCommand,
    ) -> (bool, Vec<AppCommand>) {
        let mut left = Vec::new();
        let mut taken = false;
        let mut asked = Vec::new();
        for service in self.services.all_mut() {
            let Handled::Taken { edit, answers } =
                service.receive(command, self.queue.changes(), &self.seen)
            else {
                continue;
            };

            if let Some(edit) = edit {
                left.extend(settled(&mut self.queue, edit, &self.catalogs, &self.seen));
            }

            taken = true;
            asked.extend(answers);
        }

        self.tell_taken_back(ctx, left);
        (taken, asked)
    }

    /// Takes what a service made of a click App ran for it.
    fn take_handled(&mut self, ctx: &egui::Context, handled: Handled) {
        let Handled::Taken { edit, answers } = handled else {
            return;
        };

        if let Some(edit) = edit {
            self.take_edit(ctx, edit);
        }

        self.run_asked(ctx, answers);
    }

    /// Takes `edit`, a copy of the queue a click changed, without what came
    /// along with a change the click took back.
    pub(super) fn take_edit(&mut self, ctx: &egui::Context, edit: ChangeSet) {
        let left = settled(&mut self.queue, edit, &self.catalogs, &self.seen);
        self.tell_taken_back(ctx, left);
    }

    /// One change that leaves is what the user clicked. With more, the note
    /// names what went with it.
    fn tell_taken_back(&mut self, ctx: &egui::Context, left: Vec<ChangeView>) {
        if left.len() < 2 {
            return;
        }

        let left = self.services.boot.menu().name_defaults(left);
        let changes = self
            .catalogs
            .name_packages(left)
            .iter()
            .map(|view| i18n::changes::sentence(ctx, &view.summary))
            .collect::<Vec<_>>()
            .join(", ");

        let text = i18n::text_with(
            ctx,
            "toast-taken-back",
            &[("changes", Arg::from(changes.as_str()))],
        );

        self.toasts.add(toasts::Kind::Info, text);
    }

    /// Every service's results since the last frame, and what it asks for.
    pub(super) fn take_page_services(&mut self, ctx: &egui::Context) {
        let page = self.state.page;
        self.services.view(page);
        self.services.units.search(self.palette.is_open());
        let snapshot = Arc::clone(&self.seen);
        self.ask_services(ctx, |service| service.take(page, &snapshot));
    }

    /// Only the sender of `plan` hears of its start, so a sender whose
    /// own plan is refused never takes another plan's run for its own.
    pub(super) fn services_plan_started(&mut self, ctx: &egui::Context, plan: PlanId) {
        let Some(owner) = self.services.waiting.answered(plan) else {
            return;
        };

        match owner {
            Owner::Queue => self.queue.plan_started(),
            Owner::Mirrorlist => self.services.maintenance.mirrorlist_started(),
            Owner::Units => self.services.units.run_started(plan),
            Owner::Maintenance
            | Owner::Users
            | Owner::Configs
            | Owner::BootRepair
            | Owner::Network => {}
        }

        self.ask_owner(ctx, owner, |service| service.plan_started());
    }

    pub(super) fn services_plan_refused(&mut self, ctx: &egui::Context, plan: PlanId) {
        if let Some(owner) = self.services.waiting.answered(plan) {
            self.owner_refused(ctx, owner);
        }
    }

    /// The plan `owner` sent never starts, refused by App as it was sent or
    /// by the apply service later.
    pub(super) fn owner_refused(&mut self, ctx: &egui::Context, owner: Owner) {
        match owner {
            Owner::Queue => self.queue.plan_refused(),
            Owner::Mirrorlist => self.services.maintenance.mirrorlist_refused(),
            Owner::Maintenance
            | Owner::Users
            | Owner::Configs
            | Owner::BootRepair
            | Owner::Units
            | Owner::Network => {}
        }

        self.ask_owner(ctx, owner, |service| service.plan_refused());
    }

    pub(super) fn services_plan_finished(&mut self, ctx: &egui::Context, end: PlanEnd) {
        self.ask_services(ctx, |service| service.plan_finished(end));

        // The page in view reads again when it is fed the next time.
        ctx.request_repaint();
    }

    fn ask_services(
        &mut self,
        ctx: &egui::Context,
        ask: impl FnMut(&mut dyn PageService) -> Vec<AppCommand>,
    ) {
        let asked: Vec<_> = self.services.all_mut().flat_map(ask).collect();

        self.run_asked(ctx, asked);
    }

    fn ask_owner(
        &mut self,
        ctx: &egui::Context,
        owner: Owner,
        ask: impl FnOnce(&mut dyn PlanOwner) -> Vec<AppCommand>,
    ) {
        let asked = self.services.owned_mut(owner).map(ask).unwrap_or_default();
        self.run_asked(ctx, asked);
    }

    fn run_asked(&mut self, ctx: &egui::Context, asked: Vec<AppCommand>) {
        for command in asked {
            self.run_app(ctx, command);
        }
    }
}

/// What left the queue with `edit`.
fn settled(
    queue: &mut Queue,
    mut edit: ChangeSet,
    catalogs: &Catalogs,
    snapshot: &Snapshot,
) -> Vec<ChangeView> {
    let left = together::settle(queue.changes(), &mut edit, &catalogs.switches(), snapshot);
    queue.take_click(edit);
    left
}
