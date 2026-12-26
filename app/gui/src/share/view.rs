//! The links hold the key to the paste, so they are only shown and copied
//! when asked, never logged.

use std::borrow::Cow;
use std::sync::Arc;

use egui::{Align, Id, Label, Layout, Ui, vec2};
use toolbox_gui_kit::fonts::{BODY, Weight};
use toolbox_gui_kit::widgets::{
    ButtonKind, Confirmation, DialogWidth, Modal, PillButton, Tone, banner, confirm_buttons,
    icon_button_width, loading_label, menu_button, menu_item, pill_width, push_height, rich,
};
use toolbox_gui_kit::{UiExt as _, toasts};
use toolbox_privatebin::{Paste, SERVER};
use toolbox_services::share::{Upload, UploadProblem};
use toolbox_state::diagnostics::{Redacted, UploadFailure};

use super::preview;
use crate::command::{AppCommand, Command, CommandSender};
use crate::i18n::Arg;
use crate::{i18n, links};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Subject {
    Report,
    Output,
}

/// A question asked before the text goes out or the paste goes away.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Question {
    /// Holds the text it shows, so the text that goes out is the text the
    /// user read, whatever comes in meanwhile.
    Upload(Arc<Redacted>),
    /// Holds the paste of the click, as another upload can end meanwhile.
    /// Opening the delete link removes it for everyone.
    Delete(Paste),
}

/// One upload as its view needs it.
#[derive(Debug)]
pub struct ShareView<'a> {
    pub upload: &'a Upload,
    pub subject: Subject,
    pub commands: &'a CommandSender,
    /// Sent by Dismiss, under the link and under a failure.
    pub hide: Command,
}

impl Subject {
    pub(super) const fn as_str(self) -> &'static str {
        match self {
            Self::Report => "report",
            Self::Output => "output",
        }
    }
}

impl ShareView<'_> {
    pub(super) fn text(&self, ctx: &egui::Context, id: &str) -> Cow<'static, str> {
        i18n::text_with(ctx, id, &[("subject", Arg::from(self.subject.as_str()))])
    }
}

/// The link in one row: Copy link, Dismiss, then the other link actions
/// (open, the delete link) in a ⋮ menu at the end, as a row's menu is.
///
/// Without a paste, the running upload or its failure is shown instead.
pub fn row(ui: &mut Ui, view: &ShareView<'_>, asking: &mut Option<Question>) -> bool {
    let Some(paste) = view.upload.paste() else {
        return running_or_failed(ui, view);
    };

    let ctx = ui.ctx().clone();
    let text = |id: &str| view.text(&ctx, id);
    ui.horizontal(|ui| {
        // As tall as the buttons before the text comes, so it centres on
        // their middle and not on egui's shorter row.
        ui.set_min_height(push_height(ui));
        ui.label(rich(
            ui,
            &text("share-uploaded-short"),
            Weight::SemiBold,
            BODY,
            ui.tokens().text,
        ));

        // The link takes the room the buttons leave and is cut there, so
        // it can be read and checked before it is copied.
        let (copy_link, hide) = (text("share-copy-link"), text("common-dismiss"));
        let gap = ui.spacing().item_spacing.x;
        let widths = pill_width(ui, &copy_link) + pill_width(ui, &hide) + icon_button_width();
        let buttons = gap.mul_add(3.0, widths);
        let room = (ui.available_width() - buttons).max(0.0);
        ui.allocate_ui_with_layout(
            vec2(room, push_height(ui)),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.set_width(room);
                ui.add(Label::new(paste.link.as_str()).truncate());
            },
        );

        if PillButton::new(&copy_link, ButtonKind::Primary)
            .show(ui)
            .clicked()
        {
            copy(
                &ctx,
                view.commands,
                paste.link.as_str(),
                "share-link-copied",
            );
        }

        if PillButton::new(&hide, ButtonKind::Soft).show(ui).clicked() {
            view.commands.send(view.hide.clone());
        }

        menu_button(ui, &text("share-link-actions"), |ui| {
            let open = ui.enabled_ui(ours(paste), |ui| menu_item(ui, &text("share-open-link")));

            if open.inner.clicked() {
                links::open(&ctx, &paste.link);
            }

            if menu_item(ui, &text("share-copy-delete-link")).clicked() {
                copy(
                    &ctx,
                    view.commands,
                    paste.delete_link.as_str(),
                    "share-delete-link-copied",
                );
            }

            if menu_item(ui, &text("share-delete-now")).clicked() {
                *asking = Some(Question::Delete(paste.clone()));
            }
        });
    });

    true
}

/// The running upload or why it failed. Returns whether it drew anything.
fn running_or_failed(ui: &mut Ui, view: &ShareView<'_>) -> bool {
    let ctx = ui.ctx().clone();
    match view.upload {
        Upload::Idle | Upload::Done(_) => return false,
        Upload::Running => {
            loading_label(ui, &view.text(&ctx, "share-uploading"));
        }
        Upload::Failed(problem) => {
            let text = failure(&ctx, view, problem);
            let dismiss = i18n::text(&ctx, "common-dismiss");
            if banner(ui, Tone::Error, &text, &[&dismiss]).value == Some(0) {
                view.commands.send(view.hide.clone());
            }
        }
    }

    true
}

/// Why the upload failed, with the system's words when there are any.
fn failure(
    ctx: &egui::Context,
    view: &ShareView<'_>,
    problem: &UploadProblem,
) -> Cow<'static, str> {
    let words = view.text(ctx, failure_id(problem.kind()));
    let Some(detail) = problem.detail() else {
        return words;
    };

    i18n::text_with(
        ctx,
        "share-upload-detail",
        &[
            ("problem", Arg::from(&words)),
            ("detail", Arg::from(detail)),
        ],
    )
}

/// Only the paste server's own links open, whatever came back.
fn ours(paste: &Paste) -> bool {
    paste.link.as_str().starts_with(&format!("{SERVER}/?"))
}

/// The open question, if any. Returns the text the user agreed to upload.
pub fn ask(
    ctx: &egui::Context,
    view: &ShareView<'_>,
    asking: &mut Option<Question>,
) -> Option<Arc<Redacted>> {
    let question = asking.as_ref()?;

    let words = |id: &str| view.text(ctx, id);

    // The text to check needs the room, the delete only a sentence.
    let (title, confirm, kind, width) = match question {
        Question::Upload(_) => (
            "share-upload-question",
            "share-upload-confirm",
            ButtonKind::Primary,
            DialogWidth::Wide,
        ),
        Question::Delete(_) => (
            "share-delete-question",
            "share-delete-confirm",
            ButtonKind::Danger,
            DialogWidth::Medium,
        ),
    };

    let title = words(title);
    let close = i18n::text(ctx, "dialog-close");
    let id = Id::unique("toolbox_gui::share::question").with(view.subject.as_str());
    let outcome = Modal::new(id, &title)
        .title_bar(&close)
        .width(width)
        .show_answered(
            ctx,
            |ui| match question {
                Question::Upload(text) => preview::show(ui, view, text),
                Question::Delete(_) => {
                    ui.add(Label::new(words("share-delete-detail")).wrap());
                }
            },
            |ui| confirm_buttons(ui, &words("common-cancel"), &words(confirm), kind),
        );

    if !outcome.closed && outcome.inner.is_none() {
        return None;
    }

    preview::forget(ctx, view.subject);

    let answered = asking.take()?;
    if outcome.inner != Some(Confirmation::Confirmed) {
        return None;
    }

    match answered {
        Question::Upload(text) => Some(text),
        Question::Delete(paste) => {
            links::open(ctx, &paste.delete_link);

            // The links lead nowhere once the paste is gone.
            if view.upload.paste() == Some(&paste) {
                view.commands.send(view.hide.clone());
            }

            None
        }
    }
}

pub fn copy(ctx: &egui::Context, commands: &CommandSender, text: &str, id: &str) {
    ctx.copy_text(text.to_owned());

    commands.send(AppCommand::Toast {
        kind: toasts::Kind::Info,
        text: i18n::text(ctx, id).into_owned(),
    });
}

const fn failure_id(kind: UploadFailure) -> &'static str {
    match kind {
        UploadFailure::Network => "share-upload-network",
        UploadFailure::Refused => "share-upload-refused",
        UploadFailure::BadAnswer => "share-upload-bad-answer",
        UploadFailure::Seal => "share-upload-seal",
        UploadFailure::Stopped => "share-upload-stopped",
    }
}
