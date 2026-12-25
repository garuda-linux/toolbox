//! What tells the user that a run ended while they looked elsewhere.

use std::borrow::Cow;

use toolbox_core::features::PlanEnd;
use toolbox_gui_kit::toasts;
use toolbox_gui_kit::widgets::Tone;
use toolbox_system::Notification;

use super::looked_at;
use crate::app::App;
use crate::i18n::{self, Arg};
use crate::pages::users::texts;
use crate::shell::end_words;

impl App {
    pub(super) fn tell_finished(&mut self, ctx: &egui::Context, end: PlanEnd) {
        self.notify_finished(ctx, end);
        self.toast_finished(ctx, end);
        self.tell_cut_off(ctx);
    }

    /// Pacman lists a package before its install script ran, so the
    /// stopped install leaves the queue as done.
    fn tell_cut_off(&mut self, ctx: &egui::Context) {
        let Some(action) = self.console.cut_off() else {
            return;
        };

        let (Some(packages), Some(command)) = (action.installs(), action.reinstall_command())
        else {
            return;
        };

        let names = toolbox_text::joined(packages.iter());

        let text = i18n::text_with(
            ctx,
            "toast-install-stopped",
            &[
                ("packages", Arg::from(names.as_str())),
                ("command", Arg::from(command.as_str())),
            ],
        );

        self.toasts.add(toasts::Kind::Error, text);
    }

    /// A bubble only while the user looks elsewhere. The Console says the
    /// same to a user who watches.
    fn notify_finished(&self, ctx: &egui::Context, end: PlanEnd) {
        let Some(notifier) = &self.notifier else {
            return;
        };

        if ctx.input(looked_at) {
            return;
        }

        let failed_body = "notify-failed-body";
        let (summary, body) = match end_words(ctx, &self.console, self.mode) {
            Some((words, tone)) => (words, (tone == Tone::Error).then_some(failed_body)),
            None => match end {
                PlanEnd::Succeeded => (
                    i18n::text(ctx, "notify-applied"),
                    Some("notify-applied-body"),
                ),
                PlanEnd::Failed | PlanEnd::Stopped => {
                    (i18n::text(ctx, "notify-failed"), Some(failed_body))
                }
            },
        };

        notifier.show(Notification {
            summary: summary.into_owned(),
            body: body.map_or_else(String::new, |id| i18n::text(ctx, id).into_owned()),
        });
    }

    /// An account or password run names what it did, as its page does not.
    fn applied_words(&self, ctx: &egui::Context) -> Cow<'static, str> {
        let run = self.services.users.run();
        run.done()
            .and_then(|_| texts::run(ctx, run))
            .unwrap_or_else(|| i18n::text(ctx, "toast-plan-succeeded"))
    }

    /// A run ended while the Console was hidden, so nothing on screen says
    /// how it went.
    fn toast_finished(&mut self, ctx: &egui::Context, end: PlanEnd) {
        if self.state.console_open {
            return;
        }

        let (kind, text) = match end_words(ctx, &self.console, self.mode) {
            Some((words, Tone::Error)) => (toasts::Kind::Error, words),
            Some((words, _)) => (toasts::Kind::Info, words),
            None => match end {
                PlanEnd::Succeeded => (toasts::Kind::Info, self.applied_words(ctx)),
                PlanEnd::Failed | PlanEnd::Stopped => {
                    (toasts::Kind::Error, i18n::text(ctx, "toast-plan-failed"))
                }
            },
        };

        self.toasts.add(kind, text);
    }
}
