mod controls;
pub mod focus;
mod header;
mod idle;
mod list;
mod lock;
mod mirror;
mod output;
mod rim;
mod sheet;
mod state;
mod unit_log;

#[cfg(any(test, feature = "testing"))]
pub use sheet::layer;
pub use sheet::{Place, cover, out};
pub use state::end_words;
#[cfg(test)]
mod tests;

use egui::{Align, Context, CornerRadius, Frame, Id, Rect, Response, Ui, vec2};
use list::steps;
use toolbox_core::features::console::{HelperFailure, REVIEW_HISTORY_LINES};
use toolbox_core::features::services::daemon_reload;
use toolbox_gui_kit::fonts::SMALL;
use toolbox_gui_kit::terminal_view::TerminalView;
use toolbox_gui_kit::theme::CARD_RADIUS;
use toolbox_gui_kit::widgets::{Tone, banner, terminal_focus_line};
use toolbox_gui_kit::{UiExt as _, tokens};
use toolbox_plan::protocol::{Mode, names_older_app};
use toolbox_plan::{Editor, StepId};
use toolbox_system::pkexec::Refusal;

use crate::apply::Problem;
use crate::command::{AppCommand, Command, CommandSender, ConsoleCommand, UiCommand};
use crate::console::{Console, ConsoleRefusal, Status, StepRow, StepState};
use crate::i18n;
use crate::i18n::Arg;

const STEPS_HEIGHT: f32 = tokens::Sizes::DEFAULT.steps_height;
const SHEET_RADIUS: u8 = toolbox_gui_kit::theme::POPOVER_RADIUS;
const STATE_SIZE: f32 = SMALL;
const STEP_ROW_HEIGHT: f32 = tokens::Sizes::DEFAULT.step_row_height;

#[derive(Clone, Copy, Debug)]
pub(super) struct Sheet {
    pub open: bool,
    /// The shortcut opened or closed it, so it jumps rather than slides.
    pub instant: bool,
    pub mode: Mode,
}

#[derive(Clone, Copy, Debug)]
pub struct At {
    pub sheet: Sheet,
    pub place: Place,
    /// A config file's editor runs. The page that tells how to go on lies
    /// under the sheet.
    pub editing: Option<Editor>,
    /// Whether pacman's database is locked, as last read.
    pub locked: bool,
}

/// Draws the sheet at its place over the page. `queue` draws the queued
/// changes into the header, at least `queue_least` wide. Returns the sheet's
/// rect while any of it shows, so the footer and the toasts keep clear.
pub fn show(
    ctx: &Context,
    at: At,
    console: &mut Console,
    commands: &CommandSender,
    queue_least: f32,
    queue: impl FnOnce(&mut Ui),
) -> Option<Rect> {
    let _ui = tracing::trace_span!("console ui").entered();
    let At {
        sheet,
        place,
        editing,
        locked,
    } = at;

    let tokens = tokens::current(ctx);
    let frame = Frame::new()
        .fill(tokens.pane)
        .corner_radius(CornerRadius {
            nw: SHEET_RADIUS,
            ne: SHEET_RADIUS,
            sw: 0,
            se: 0,
        })
        .inner_margin(tokens.sizes.sheet_padding);

    if sheet.open && sheet::escape_closes(ctx) {
        commands.send(Command::Keyed(UiCommand::ToggleConsole));
    }

    let grip = i18n::text(ctx, "console-resize");
    let shown = sheet::show(ctx, place, &grip, frame, |ui| {
        ui.name_pane(&i18n::text(ui.ctx(), "pane-console"));
        header::show(ui, console, sheet.mode, commands, queue_least, queue);
        notices(ui, console, editing);
        older_app(ui, console, commands);
        output::share(ui, console, commands);
        steps(ui, console.steps(), sheet.mode);
        mirror::offer(ui, console, commands);
        lock::hint(ui, console, locked, commands);
        unit_log::offer(ui, console, commands);
        terminal(ui, console, commands);
    })?;

    if shown.dragged_shut {
        commands.send(UiCommand::ToggleConsole);
    }

    Some(shown.rect)
}

/// How to save and quit in `editor`, with its default keys.
const fn editing_id(editor: Editor) -> &'static str {
    match editor {
        Editor::Micro => "console-editing-micro",
        Editor::Nano => "console-editing-nano",
        Editor::Vim | Editor::Neovim | Editor::Vi | Editor::Helix => "console-editing-vi",
        Editor::Emacs => "console-editing-emacs",
        Editor::Joe => "console-editing-joe",
        Editor::Mcedit => "console-editing-mcedit",
        Editor::Ne => "console-editing",
    }
}

const fn refusal_id(refusal: Refusal) -> &'static str {
    match refusal {
        Refusal::Dismissed => "refusal-dismissed",
        Refusal::Denied => "refusal-denied",
        Refusal::NoAgent => "refusal-no-agent",
        Refusal::HelperMissing => "refusal-helper-missing",
        Refusal::Broken => "refusal-broken",
    }
}

const fn helper_id(kind: HelperFailure) -> &'static str {
    match kind {
        HelperFailure::MissingSecret => "helper-missing-secret",
        HelperFailure::Start => "helper-start",
        HelperFailure::Pkexec => "helper-pkexec",
        HelperFailure::NoPipes => "helper-no-pipes",
        HelperFailure::Lost => "helper-lost",
        HelperFailure::Ended => "helper-ended",
        HelperFailure::UserSteps => "helper-user-steps",
    }
}

fn notices(ui: &mut Ui, console: &Console, editing: Option<Editor>) {
    let ctx = ui.ctx().clone();
    let mut notice = |tone: Tone, text: &str| {
        banner(ui, tone, text, &[]);
        ui.add_space(ui.tokens().sizes.control_gap);
    };

    if let Some(editor) = editing {
        notice(Tone::Neutral, &i18n::text(&ctx, editing_id(editor)));
    }

    if let Some(refusal) = console.refusal() {
        let id = match refusal {
            ConsoleRefusal::Busy => "console-busy",
            ConsoleRefusal::CutOff => "console-cut-off",
        };

        notice(Tone::Warning, &i18n::text(&ctx, id));
    }

    if let Some((unit, scope)) = console.older_file() {
        let unit = ("unit", Arg::from(unit.as_str()));
        let command = ("command", Arg::from(daemon_reload(scope)));
        let older = i18n::text_with(&ctx, "console-older-unit-file", &[unit, command]);
        notice(Tone::Warning, &older);
    }

    if console.others_run() {
        notice(Tone::Neutral, &i18n::text(&ctx, "console-others-run"));
    }

    if console.cancel_waits() {
        notice(Tone::Neutral, &i18n::text(&ctx, "console-cancel-waits"));
    }

    if console.review_cut() {
        let lines = Arg::from(REVIEW_HISTORY_LINES);
        let cut = i18n::text_with(&ctx, "console-review-cut", &[("lines", lines)]);
        notice(Tone::Warning, &cut);
    }

    if let Some(reason) = console.rejected().filter(|reason| !names_older_app(reason)) {
        notice(
            Tone::Error,
            &i18n::text_with(&ctx, "console-rejected", &[("reason", Arg::from(reason))]),
        );
    }

    match console.problem() {
        Some(Problem::Refused(refusal)) => {
            notice(Tone::Error, &i18n::text(&ctx, refusal_id(*refusal)));
        }
        Some(Problem::HelperFailed(fault)) => {
            let detail = fault.detail();
            notice(
                Tone::Error,
                &i18n::text_with(
                    &ctx,
                    helper_id(fault.kind()),
                    &[("detail", Arg::from(&detail))],
                ),
            );
        }
        None => {}
    }
}

/// An update replaced the helper under the open window, which only a restart
/// brings up to it.
fn older_app(ui: &mut Ui, console: &Console, commands: &CommandSender) {
    if console.rejected().is_some_and(names_older_app)
        && warning_with_answer(ui, "console-older-app", "console-restart-app")
    {
        commands.send(ConsoleCommand::RestartApp);
    }
}

/// A warning with one button, true once it is pressed.
fn warning_with_answer(ui: &mut Ui, text_id: &'static str, answer_id: &'static str) -> bool {
    let text = i18n::text(ui.ctx(), text_id);
    let answer = i18n::text(ui.ctx(), answer_id);
    let pressed = banner(ui, Tone::Warning, &text, &[&answer]).value.is_some();
    ui.add_space(ui.tokens().sizes.control_gap);
    pressed
}

fn terminal(ui: &mut Ui, console: &mut Console, commands: &CommandSender) {
    let tokens = tokens::current(ui.ctx());
    let label = i18n::text(ui.ctx(), "console-terminal");
    let hint = i18n::text(ui.ctx(), "console-leave-hint");

    // egui puts its item spacing after the terminal too. Room left over
    // would let the resizable sheet grow by it on every frame.
    let below = ui.spacing().item_spacing.y;
    let room = (ui.available_size() - vec2(0.0, below)).max(egui::Vec2::ZERO);
    let idle = !console.has_output();
    let running = console.running();
    let fill = sheet::terminal_fill(ui.ctx());
    let output = ui
        .allocate_ui(room, |ui| {
            let framed = Frame::new()
                .fill(fill)
                .stroke(sheet::terminal_edge(ui.ctx()))
                .corner_radius(CornerRadius::same(CARD_RADIUS))
                .inner_margin(tokens.sizes.terminal_padding)
                .show(ui, |ui| {
                    let view = TerminalView::new(console.terminal_mut(), &label)
                        .ground(fill)
                        .running(running)
                        .empty(idle);

                    if running { view.hint(&hint) } else { view }.show(ui)
                });

            // Without the cursor of a run nothing else shows a key's focus.
            if !running {
                let (response, rect) = (&framed.inner.response, framed.response.rect);
                terminal_focus_line(ui, response, rect);
            }

            framed.inner
        })
        .inner;

    // An empty terminal showed only its cursor, which says nothing about
    // what it is for.
    if idle && !running {
        let ran = console.status() != Status::Idle;
        idle::idle_hint(ui, output.response.rect, ran);
    }

    focus::give_to_editor(ui.ctx(), console, &output.response);
    let focused = running && output.response.has_focus();
    sheet::terminal_focused(ui.ctx(), focused);

    if !output.bytes.is_empty() {
        commands.send(AppCommand::ConsoleInput(output.bytes));
    }

    if let Some(size) = console.resize(output.fitting) {
        commands.send(AppCommand::ConsoleResize(size));
    }
}

/// The step to have in view: the running one, and after the run the first
/// that failed.
fn followed(steps: &[StepRow]) -> Option<&StepRow> {
    let first = |wanted: fn(StepState) -> bool| steps.iter().find(|step| wanted(step.state));
    let going = first(|state| matches!(state, StepState::Running | StepState::Waiting));
    let Some(step) = going else {
        return first(|state| matches!(state, StepState::Failed(_)));
    };

    (step.state == StepState::Running).then_some(step)
}

/// Brings the step into view once as it starts or fails the run, so a
/// reader who scrolls away keeps the place until then.
fn follow(ui: &Ui, step: &StepRow, row: &Response) {
    let shown = Id::unique("console-followed-step");
    let now = (step.id, step.state);
    if ui.data(|data| data.get_temp::<(StepId, StepState)>(shown)) != Some(now) {
        row.scroll_to_me(Some(Align::Center));
        ui.data_mut(|data| data.insert_temp(shown, now));
    }
}
