use egui::{Context, Id, PointerButton, Response, Ui, UiBuilder};
use toolbox_gui_kit::widgets::{
    ButtonKind, PillButton, icon_button, icon_button_width, pill_width, split_row, trailing,
};
use toolbox_gui_kit::{icons, tokens};

use super::{focus, output};
use crate::command::{AppCommand, Command, CommandSender, UiCommand};
use crate::console::{Console, Status};
use crate::i18n;

/// The controls of the header. The status left of them draws more or fewer
/// widgets as the run goes, which would renumber the controls and drop their
/// focus, so each has a scope of its own. egui mixes the number into a pushed
/// id too.
#[derive(Clone, Copy)]
pub(super) struct Controls<'view> {
    pub console: &'view Console,
    pub commands: &'view CommandSender,
}

impl Controls<'_> {
    fn running(self) -> bool {
        self.console.status() == Status::Running && !self.console.settling()
    }

    /// The width of Cancel with the gap to the queue before it.
    fn cancel_width(self, ui: &Ui) -> f32 {
        if self.running() {
            let text = i18n::text(ui.ctx(), "console-cancel");
            queue_gap(ui) + ui.spacing().item_spacing.x + pill_width(ui, &text)
        } else {
            0.0
        }
    }

    /// The width of the menu and Close with the gaps before them. The menu's
    /// gap stays without it.
    pub(super) fn sheet_width(self, ui: &Ui) -> f32 {
        let icons = if output::has_menu(self.console) {
            2.0
        } else {
            1.0
        };

        icon_button_width().mul_add(icons, ui.spacing().item_spacing.x * 2.0)
    }

    /// The width after the queue on one line.
    fn width_after(self, ui: &Ui) -> f32 {
        let gap = if self.running() { 0.0 } else { queue_gap(ui) };
        gap + self.cancel_width(ui) + self.sheet_width(ui)
    }

    /// Whether everything fits in `room` on one line, with a queue at least
    /// `queue` wide.
    pub(super) fn fit(self, ui: &Ui, room: f32, queue: f32) -> bool {
        queue + self.width_after(ui) <= room
    }

    /// All controls, in up to `most`. Returns where they start.
    pub(super) fn one_line(self, ui: &mut Ui, most: f32, queue: impl FnOnce(&mut Ui)) -> f32 {
        in_scope(ui, "console-header-controls", |ui| {
            let left = ui.cursor().min.x;
            let cancel = self.work(ui, most - self.width_after(ui), queue);
            if cancel.is_none() {
                ui.add_space(queue_gap(ui));
            }

            let close = self.sheet(ui);
            self.keep_focus(ui.ctx(), cancel.as_ref(), &close);
            left
        })
    }

    /// The menu and Close in `line`, the queue and Cancel in `below`.
    /// Returns where the first two start.
    pub(super) fn two_lines(
        self,
        line: &mut Ui,
        below: &mut Ui,
        queue: impl FnOnce(&mut Ui),
    ) -> f32 {
        let (left, close) = in_scope(line, "console-header-controls", |ui| {
            (ui.cursor().min.x, self.sheet(ui))
        });

        let room = below.available_width() - self.cancel_width(below);
        let cancel = in_scope(below, "console-header-work", |ui| {
            self.work(ui, room, queue)
        });

        self.keep_focus(line.ctx(), cancel.as_ref(), &close);
        left
    }

    /// The queue in up to `room`, and Cancel. A count cut to last frame's
    /// room would never ask for more.
    fn work(self, ui: &mut Ui, room: f32, queue: impl FnOnce(&mut Ui)) -> Option<Response> {
        let mut rect = ui.available_rect_before_wrap();
        rect.max.x = rect.min.x + room;
        ui.scope_builder(UiBuilder::new().max_rect(rect), queue);

        self.running().then(|| {
            ui.add_space(queue_gap(ui));
            let shown = ui
                .scope_builder(own_scope("cancel"), |ui| {
                    let text = i18n::text(ui.ctx(), "console-cancel");
                    PillButton::new(&text, ButtonKind::Soft).show(ui)
                })
                .inner;

            focus::take(ui.ctx(), &shown);
            if shown.clicked() {
                self.commands.send(AppCommand::CancelPlan);
            }

            shown
        })
    }

    /// The menu and Close.
    fn sheet(self, ui: &mut Ui) -> Response {
        ui.scope_builder(own_scope("menu"), |ui| {
            output::menu(ui, self.console, self.commands);
        });

        let close = ui
            .scope_builder(own_scope("close"), |ui| {
                let text = i18n::text(ui.ctx(), "console-hide");
                icon_button(ui, icons::WINDOW_CLOSE, &text)
            })
            .inner;

        if close.clicked() {
            let hide = UiCommand::ToggleConsole;
            if close.clicked_by(PointerButton::Primary) {
                self.commands.send(hide);
            } else {
                self.commands.send(Command::Keyed(hide));
            }
        }

        close
    }

    fn keep_focus(self, ctx: &Context, cancel: Option<&Response>, close: &Response) {
        focus::take(ctx, close);
        focus::keep_in_header(ctx, self.running(), cancel, close);
    }
}

/// The line above the header while a review waits for Build Package: the hint
/// and Build Package. The header has no room for either beside its own buttons.
pub(super) fn review_hint(ui: &mut Ui, console: &Console, commands: &CommandSender) {
    if !console.review_waits() || console.review_cut() {
        return;
    }

    let ctx = ui.ctx().clone();
    let label = i18n::text(&ctx, "console-continue");

    // The button keeps its width and the hint wraps in the rest, so the
    // sheet never grows wider than the window.
    let ((), proceed) = split_row(
        ui,
        pill_width(ui, &label),
        |ui| {
            let hint = i18n::text(&ctx, "console-review-hint");
            ui.add(egui::Label::new(hint.as_ref()).wrap());
        },
        // Never the default: Enter reaches the review as the terminal's key,
        // and only a click on this button sends `y`.
        |ui| {
            ui.push_id("console-continue", |ui| {
                PillButton::new(&label, ButtonKind::Primary).show(ui)
            })
            .inner
        },
    );

    if proceed.clicked() {
        commands.send(AppCommand::ConsoleInput(b"y\r".to_vec()));
    }
}

fn queue_gap(ui: &Ui) -> f32 {
    tokens::current(ui.ctx()).sizes.card_gap
}

fn in_scope<R>(ui: &mut Ui, id: &str, body: impl FnOnce(&mut Ui) -> R) -> R {
    ui.push_id(id, |ui| trailing(ui, body)).inner
}

fn own_scope(control: &str) -> UiBuilder {
    UiBuilder::new().scope_id(Id::unique("toolbox_gui::console::controls").with(control))
}
