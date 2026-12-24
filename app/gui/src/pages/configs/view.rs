//! The text of a file that is only shown: selectable, never changed.
//! Closing the dialog drops the text.

use egui::{Context, Id, Label, TextEdit, Ui};
use toolbox_core::features::configs::viewing::{View, Viewed};
use toolbox_gui_kit::UiExt as _;
use toolbox_gui_kit::widgets::{
    ButtonKind, DialogWidth, Modal, Tone, banner, loading_label, pill_button, pill_width,
    right_buttons, text_box,
};

use super::texts;
use crate::command::ConfigsCommand;
use crate::i18n;
use crate::i18n::Arg;
use crate::pages::PageContext;

/// The frame `text_box` draws above and below its scrolled room.
const BOX_PADDING: f32 = 20.0;

/// Nothing without a file to show.
pub fn show(ctx: &Context, context: &PageContext<'_>, view: &View) {
    // Only a read text needs the width, a line saying it is read or why
    // it was not fits a small dialog.
    let (path, read, width) = match view {
        View::Idle => return,
        View::Shown(path, read) => (path, Some(read), DialogWidth::Wide),
        View::Reading(path) | View::Failed(path, _) => (path, None, DialogWidth::Small),
    };

    let path = path.to_string();
    let title = i18n::text_with(ctx, "configs-view-title", &[("path", Arg::from(&path))]);
    let close = i18n::text(ctx, "dialog-close");

    let outcome = Modal::new(Id::unique("toolbox_gui::configs::view"), &title)
        .title_bar(&close)
        .width(width)
        .show(ctx, |ui| {
            super::stacked(
                ui,
                |ui| body(ui, view, &path),
                |ui| buttons(ui, context, read),
            )
        });

    if outcome.closed || outcome.inner {
        context.commands.send(ConfigsCommand::CloseView);
    }
}

fn body(ui: &mut Ui, view: &View, path: &str) {
    let ctx = ui.ctx().clone();
    match view {
        View::Idle => {}
        View::Reading(_) => {
            let text =
                i18n::text_with(&ctx, "configs-status-reading", &[("path", Arg::from(path))]);

            loading_label(ui, &text);
        }
        View::Failed(_, problem) => {
            let text = texts::view_problem(&ctx, problem.code, path);
            banner(ui, Tone::Error, &text, &[]);
        }
        View::Shown(_, read) => shown(ui, read, path),
    }
}

fn shown(ui: &mut Ui, read: &Viewed, path: &str) {
    let ctx = ui.ctx().clone();
    let target = read.path.to_string();
    if target != path {
        let text = i18n::text_with(
            &ctx,
            "configs-view-link",
            &[("path", Arg::from(path)), ("target", Arg::from(&target))],
        );

        ui.add(Label::new(text).wrap());
    }

    let note = i18n::text_with(
        &ctx,
        "configs-problem-read-only",
        &[("path", Arg::from(path))],
    );

    ui.add(Label::new(note).wrap());

    ui.add_space(ui.tokens().sizes.card_gap);

    let mut text = read.content.as_str();
    let name = i18n::text_with(&ctx, "configs-view-title", &[("path", Arg::from(path))]);

    let room = (super::text_room(ui) - BOX_PADDING).max(super::MIN_TEXT_HEIGHT);

    text_box(
        ui,
        (&name, &name),
        TextEdit::multiline(&mut text).code_editor(),
        room,
    );
}

/// Copy all, once a text was read, and Close.
fn buttons(ui: &mut Ui, context: &PageContext<'_>, read: Option<&Viewed>) -> bool {
    let ctx = ui.ctx().clone();
    let text = |id: &str| i18n::text(&ctx, id);
    let copy_all = read.map(|_| text("configs-copy-all"));
    let close = text("configs-close");
    let widths: Vec<f32> = copy_all
        .iter()
        .map(|copy| pill_width(ui, copy))
        .chain([pill_width(ui, &close)])
        .collect();

    right_buttons(ui, &widths, |ui| {
        if let (Some(read), Some(copy_all)) = (read, &copy_all)
            && pill_button(ui, copy_all, ButtonKind::Soft).clicked()
        {
            crate::share::view::copy(
                &ctx,
                context.commands,
                read.content.as_str(),
                "common-copied",
            );
        }

        pill_button(ui, &close, ButtonKind::Primary).clicked()
    })
}
