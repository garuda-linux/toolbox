//! Closing the window while a plan runs would cancel it unseen, and
//! closing it over a Config Files review or a merge text typed by hand
//! would drop the edit, so the window asks first. The app shortcuts that
//! could close it wait while a program in the Console owns the keys.

use egui::{Context, Id, Label, Ui, ViewportCommand};
use toolbox_core::features::configs::session::EditedFile;
use toolbox_core::features::console::run::RunName;
use toolbox_gui_kit::fonts::{BODY, Weight};
use toolbox_gui_kit::widgets::{Confirmation, Modal, confirm_buttons_iconed, rich};
use toolbox_gui_kit::{icons, terminal_view, tokens};

use super::App;
use crate::apply::ApplyCommand;
use crate::command::UiCommand;
use crate::command::shortcuts::Dialog;
use crate::i18n::{self, Arg};
use crate::shell::Palette;

#[derive(Debug, Default)]
pub(super) struct Closing {
    asking: bool,
    /// The window closes once the cancelled plan ended.
    after_run: bool,
    /// The next close asks no more.
    edit_dropped: bool,
    then: Then,
}

/// What follows the closed window.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Then {
    #[default]
    Nothing,
    /// The installed app starts in its place.
    Restart,
}

impl Closing {
    /// The cancel may wait for a step to end, and the window would sit
    /// there unchanged meanwhile, so the shell shows a note until then.
    pub(super) const fn stopping(&self) -> bool {
        self.after_run
    }

    pub(super) fn restarts(&self) -> bool {
        self.then == Then::Restart
    }
}

/// What would be lost by closing now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Question {
    Running,
    /// Only the editor of a configuration file runs, which applies nothing.
    Editor,
    Edit,
}

/// The text ids of a question.
struct Texts {
    question: &'static str,
    detail: &'static str,
    keep: &'static str,
    quit: &'static str,
}

impl Question {
    const fn texts(self) -> Texts {
        match self {
            Self::Running => Texts {
                question: "close-running-question",
                detail: "close-running-detail",
                keep: "close-running-keep",
                quit: "close-running-quit",
            },
            Self::Editor | Self::Edit => Texts {
                question: "close-edit-question",
                detail: "close-edit-detail",
                keep: "close-edit-keep",
                quit: "close-edit-quit",
            },
        }
    }
}

impl App {
    pub(super) fn guard_close(&mut self, ctx: &Context) {
        let asked = ctx.input(|input| input.viewport().close_requested());
        if !asked {
            return;
        }

        // Quit was confirmed already, so the window waits for the run again
        // and asks nothing.
        if self.closing.after_run {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            return;
        }

        if self.at_stake().is_some() {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.closing.asking = true;
        }
    }

    pub(super) fn close_to_restart(&mut self, ctx: &Context) {
        self.closing.then = Then::Restart;
        ctx.send_viewport_cmd(ViewportCommand::Close);
    }

    pub(super) fn close_after_run(&mut self, ctx: &Context) {
        if core::mem::take(&mut self.closing.after_run) {
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
    }

    pub(super) fn ask(&mut self, ctx: &Context) {
        if !self.closing.asking {
            return;
        }

        // The plan ended or the edit was applied while the question was
        // open, so nobody has said quit yet. A run that ended may leave an
        // edit to ask about instead.
        let Some(asking) = self.at_stake() else {
            self.closing.asking = false;
            self.closing.then = Then::Nothing;
            return;
        };

        let texts = asking.texts();
        let files = self.edited_files();
        let tokens = tokens::current(ctx);
        let question = i18n::text(ctx, texts.question);
        let close = i18n::text(ctx, "dialog-close");
        let body = |ui: &mut Ui| {
            let detail = i18n::text_with(ctx, texts.detail, &[("files", Arg::from(&files))]);
            ui.add(Label::new(rich(ui, &detail, Weight::Plain, BODY, tokens.secondary)).wrap());
        };

        let modal = Modal::new(Id::unique("toolbox_gui::app::closing"), &question)
            .title_bar(&close)
            .show_answered(ctx, body, |ui| {
                confirm_buttons_iconed(
                    ui,
                    &i18n::text(ctx, texts.keep),
                    &i18n::text(ctx, texts.quit),
                    Some(icons::WINDOW_CLOSE),
                )
            });

        if modal.inner == Some(Confirmation::Confirmed) {
            match asking {
                Question::Running => {
                    self.closing.after_run = true;

                    self.send_apply(ApplyCommand::Cancel);
                }
                Question::Editor => {
                    self.closing.after_run = true;
                    self.closing.edit_dropped = true;

                    self.send_apply(ApplyCommand::Cancel);
                }
                Question::Edit => {
                    self.closing.edit_dropped = true;

                    ctx.send_viewport_cmd(ViewportCommand::Close);
                }
            }
        }

        if modal.inner.is_some() || modal.closed {
            self.closing.asking = false;
            if modal.inner != Some(Confirmation::Confirmed) {
                self.closing.then = Then::Nothing;
            }
        }
    }

    /// The files whose edits closing the window now would drop.
    fn edited_files(&self) -> String {
        let configs = &self.services.configs;
        let config = if let RunName::Edit { file } = self.console.run_name()
            && self.console.running()
        {
            Some(file.clone())
        } else {
            configs.unapplied().map(EditedFile::to_string)
        };

        let mut files: Vec<String> = config
            .into_iter()
            .chain(self.pages.undecided_merges().map(str::to_owned))
            .collect();

        files.sort();
        files.dedup();
        files.join(", ")
    }

    /// What closing the window now would lose. A run comes first: its end
    /// may still write the edit.
    fn at_stake(&self) -> Option<Question> {
        if self.console.running() {
            match self.console.run_name() {
                RunName::Edit { file: _ } => return Some(Question::Editor),
                RunName::Queue
                | RunName::Changes
                | RunName::Unit {
                    operation: _,
                    unit: _,
                } => return Some(Question::Running),
                // A log that is only read and a test lose nothing.
                RunName::Logs { unit: _ } | RunName::Test => {}
            }
        }

        let edits = self.services.configs.unapplied().is_some()
            || self.pages.undecided_merges().next().is_some();

        (edits && !self.closing.edit_dropped).then_some(Question::Edit)
    }
}

/// The shortcuts pressed this frame. A program in the Console gets every
/// key but the pages' digits, Ctrl+Tab leaves it. An open dialog leaves
/// only Quit and the zoom, and the palette its own shortcut too.
pub(super) fn pressed(ctx: &Context, palette: &Palette) -> Vec<UiCommand> {
    let terminal_owns_keys = terminal_view::owns_keys(ctx);
    #[cfg(debug_assertions)]
    crate::debug_overlay::follow_f12(ctx, terminal_owns_keys);

    if terminal_owns_keys {
        return ctx.input_mut(UiCommand::pressed_over_terminal);
    }

    let dialog = if palette.holds_keyboard(ctx) {
        Some(Dialog::Palette)
    } else {
        ctx.memory(egui::Memory::top_modal_layer)
            .map(|_| Dialog::Other)
    };

    let text_focused = ctx.text_edit_focused();
    ctx.input_mut(|input| match dialog {
        Some(dialog) => UiCommand::pressed_over_dialog(input, text_focused, dialog),
        None => UiCommand::pressed(input, text_focused),
    })
}
