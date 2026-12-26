use egui::{UserAttentionType, ViewportCommand};
use toolbox_gui_kit::toasts;
use toolbox_instance::bus::queue::Answered;
use toolbox_services::queue::{Console, Flushed};

use super::App;
use crate::command::{AppCommand, DiagnosticsCommand, UiCommand};
use crate::instance::{Arrival, Front, Opens};
use crate::page::PageId;
use crate::{i18n, page_ui};

impl App {
    /// Shows the window, opens the page and starts its action. On Wayland
    /// the compositor decides, so the window asks for focus (X11 honours
    /// it) and for attention.
    pub(super) fn arrive(&mut self, ctx: &egui::Context, arrival: Arrival) {
        let minimized = ctx.input(|input| input.viewport().minimized.unwrap_or(false));
        let in_front = self.focused && !minimized;

        ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
        if arrival.front == Front::Behind {
            ctx.send_viewport_cmd(ViewportCommand::Focus);
            ctx.send_viewport_cmd(ViewportCommand::RequestUserAttention(
                UserAttentionType::Informational,
            ));
        }

        match arrival.opens {
            Opens::Window => {}
            // The start that asked has ended, so only the window can say why
            // nothing opens.
            Opens::Page(page) if !page_ui::listed(ctx, page) => {
                let text = i18n::text(ctx, "toast-boot-repair-hidden");
                self.toasts.add(toasts::Kind::Error, text);
            }
            Opens::Page(page) => self.run_ui(ctx, UiCommand::Navigate(page)),
            // Any process of the session can send an arrival, and a
            // collection may ask for a password, so a window that was not
            // in front only opens the page and waits for a click.
            Opens::Collect(selection) => {
                self.run_ui(ctx, UiCommand::Navigate(PageId::Diagnostics));

                // The link to the report of the question would stand above
                // the new one.
                if self.pages.asks_to_upload_report() {
                    let text = i18n::text(ctx, "toast-upload-question-open");
                    self.toasts.add(toasts::Kind::Error, text);
                } else if in_front {
                    let collect = DiagnosticsCommand::Collect(selection);
                    self.run_app(ctx, AppCommand::Diagnostics(collect));
                } else {
                    tracing::info!("a collection asked from outside waits for a click");
                }
            }
        }
    }

    /// Answers the commands that asked about the queue since the last
    /// pass. A question whose caller gave up is passed over.
    pub(super) fn answer_queue(&mut self, ctx: &egui::Context) {
        let Some(arrivals) = self.arrivals.clone() else {
            return;
        };

        for ask in arrivals.questions() {
            let Some((question, reply)) = ask.open() else {
                tracing::info!("passed over a queue command that no longer waits");
                continue;
            };

            let console = if self.console.running() {
                Console::Applying
            } else {
                Console::Idle
            };

            let answer = self.queue.answer(question, console);

            // Any process of the session can edit the queue, so a change
            // the user did not make here never lands unseen.
            match &answer {
                Ok(Answered::Edited) => self.edited_outside(ctx, "toast-queue-edited-outside"),
                // The command settles the queue against a reading of its
                // own, and the window must not go on listing what is done.
                Ok(Answered::Changes(_)) if !self.queue.changes().is_empty() => self.read_system(),
                Ok(Answered::Changes(_)) | Err(_) => {}
            }

            if reply.send(answer).is_err() {
                tracing::debug!("a command stopped waiting for the queue's answer");
            }
        }
    }

    /// Takes what another window, or a command that did not reach this one,
    /// did to the queue's file. A run settles its own queue first.
    pub(super) fn take_outside_edits(&mut self, ctx: &egui::Context) {
        let edited = !self.console.running() && self.queue.take_outside();
        if edited {
            self.edited_outside(ctx, "toast-queue-edited-elsewhere");
        }
    }

    /// The last reading may be older than what the other writer acts on.
    pub(super) fn edited_outside(&mut self, ctx: &egui::Context, note: &str) {
        self.overtaken = self.reading.is_loading();
        self.read_system();

        self.toasts.add(toasts::Kind::Info, i18n::text(ctx, note));
    }

    /// The window closes. The queue is written and the copies of Config
    /// Files go here, as the runtime stops its tasks soon after.
    pub(super) fn leave(&self) {
        match self.queue.flush() {
            Ok(Flushed::Kept) => {}
            Ok(Flushed::NoFile) if self.queue.changes().is_empty() => {}
            Ok(Flushed::NoFile) => tracing::warn!("the queued changes go with the window"),
            Err(failure) => tracing::warn!("{failure}"),
        }

        self.services.configs.leave();
    }
}
