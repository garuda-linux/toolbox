//! The page's dialogs. One is open at a time, and each keeps what is typed
//! into it until it closes. A password lives only in its dialog and in the
//! command that sends it.

mod add_group;
mod add_user;
mod edit;
mod membership;
mod password;
mod remove;
mod shell;

use std::borrow::Cow;

use egui::{Context, Id, Label, Response, TextEdit, Ui};
use toolbox_core::ChangeSet;
use toolbox_core::features::users::Refusal;
use toolbox_core::features::users::input::InputProblem;
use toolbox_gui_kit::UiExt as _;
use toolbox_gui_kit::fonts::{BODY, SMALL, Weight};
use toolbox_gui_kit::widgets::{
    ButtonKind, Confirmation, DialogWidth, Modal, SecretText, SecretTexts, check_row,
    confirm_buttons_when, confirm_buttons_why, form_note, form_row, rich, run_now_buttons,
    secret_field, secret_field_before, text_field, value_field,
};
use toolbox_services::queue::clicked::on_copy;

pub use self::add_group::AddGroup;
pub use self::add_user::AddUser;
pub use self::edit::Edit;
pub use self::membership::Membership;
pub use self::password::PasswordForm;
pub use self::remove::{RemoveGroup, RemoveUser};
use crate::i18n;
use crate::pages::PageContext;
use crate::pages::users::texts;

#[derive(Debug)]
pub enum Dialog {
    AddUser(Box<AddUser>),
    Edit(Edit),
    Password(PasswordForm),
    Groups(Membership),
    Remove(RemoveUser),
    AddGroup(AddGroup),
    RemoveGroup(RemoveGroup),
}

/// Which dialog shows, which also salts its egui id.
#[derive(Clone, Copy, Debug, Hash)]
pub enum DialogKind {
    AddUser,
    Edit,
    Password,
    Membership,
    RemoveUser,
    AddGroup,
    RemoveGroup,
}

impl DialogKind {
    /// A click beside leaves a form open.
    const fn is_form(self) -> bool {
        matches!(self, Self::AddUser | Self::Edit)
    }

    /// Its answer runs at once instead of queueing a change.
    const fn runs_now(self) -> bool {
        matches!(self, Self::AddUser | Self::Password)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Next {
    Stay,
    Close,
}

impl Dialog {
    pub fn show(&mut self, ctx: &Context, context: &PageContext<'_>) -> Next {
        match self {
            Self::AddUser(dialog) => dialog.show(ctx, context),
            Self::Edit(dialog) => dialog.show(ctx, context),
            Self::Password(dialog) => dialog.show(ctx, context),
            Self::Groups(dialog) => dialog.show(ctx, context),
            Self::Remove(dialog) => dialog.show(ctx, context),
            Self::AddGroup(dialog) => dialog.show(ctx, context),
            Self::RemoveGroup(dialog) => dialog.show(ctx, context),
        }
    }

    /// Runs before the dialog is dropped, so no password outlives it in
    /// egui's memory.
    pub fn forget(&mut self, ctx: &Context) {
        match self {
            Self::AddUser(dialog) => dialog.password.forget(ctx),
            Self::Password(dialog) => dialog.pair.forget(ctx),
            Self::Edit(_)
            | Self::Groups(_)
            | Self::Remove(_)
            | Self::AddGroup(_)
            | Self::RemoveGroup(_) => {}
        }
    }
}

/// What a dialog says, and the button that confirms it.
#[derive(Clone, Copy, Debug)]
struct Prompt<'a> {
    title: &'a str,
    confirm: &'a str,
    kind: ButtonKind,
    /// Why it cannot be confirmed yet.
    why: Option<&'a str>,
    ready: bool,
}

/// The name of a field and the note under it.
#[derive(Clone, Copy, Debug)]
pub struct FieldTexts<'a> {
    pub label: &'a str,
    pub hint: &'a str,
}

/// Why the page would refuse the click that `confirm` sends, so the dialog
/// says it before it closes.
fn click_refused(
    ctx: &Context,
    context: &PageContext<'_>,
    subject: &str,
    click: impl FnOnce(&mut ChangeSet) -> Result<(), Refusal>,
) -> Option<Cow<'static, str>> {
    let (_, answer) = on_copy(context.changes, click);
    let refusal = answer.err()?;
    Some(texts::problem(ctx, InputProblem::Refused(refusal), subject))
}

fn dialog(
    ctx: &Context,
    dialog: DialogKind,
    Prompt {
        title,
        confirm,
        kind,
        why,
        ready,
    }: Prompt<'_>,
    body: impl FnOnce(&mut Ui),
) -> (Next, bool) {
    let close = i18n::text(ctx, "dialog-close");
    let cancel = i18n::text(ctx, "common-cancel");
    let plain = Modal::new(Id::unique(("toolbox_gui::users", dialog)), title)
        .title_bar(&close)
        .width(DialogWidth::Medium);

    // A stray click beside would drop all that was typed.
    let modal = if dialog.is_form() {
        plain.form()
    } else {
        plain
    };

    let outcome = modal.show_answered(ctx, body, |ui| {
        if dialog.runs_now() {
            return run_now_buttons(ui, &cancel, confirm, kind, why, ready);
        }

        match why.filter(|_| !ready) {
            Some(why) => confirm_buttons_why(ui, &cancel, confirm, kind, Some(why)),
            None => confirm_buttons_when(ui, &cancel, confirm, kind, ready),
        }
    });

    let confirmed = ready && outcome.inner == Some(Confirmation::Confirmed);
    let closed = outcome.closed || outcome.inner.is_some();
    (if closed { Next::Close } else { Next::Stay }, confirmed)
}

pub fn field(
    ui: &mut Ui,
    FieldTexts { label, hint }: FieldTexts<'_>,
    text: &mut String,
    problem: Option<&str>,
) -> Response {
    field_with(ui, FieldTexts { label, hint }, problem, |ui| {
        let edit = TextEdit::singleline(text).desired_width(f32::INFINITY);
        value_field(ui, edit, label)
    })
}

fn password_field(
    ui: &mut Ui,
    label: &str,
    text: &mut SecretText,
    problem: Option<&str>,
) -> Response {
    let show = i18n::text(ui.ctx(), "password-show");
    let hide = i18n::text(ui.ctx(), "password-hide");
    let texts = SecretTexts {
        name: label,
        show: &show,
        hide: &hide,
    };

    field_with(ui, FieldTexts { label, hint: "" }, problem, |ui| {
        secret_field(ui, text, texts)
    })
}

/// The first of two password fields, shown by the button of the second,
/// `beside`.
fn first_password_field(
    ui: &mut Ui,
    FieldTexts { label, hint }: FieldTexts<'_>,
    text: &mut SecretText,
    problem: Option<&str>,
    beside: Option<Id>,
) -> Response {
    field_with(ui, FieldTexts { label, hint }, problem, |ui| {
        secret_field_before(ui, text, label, beside)
    })
}

fn field_with(
    ui: &mut Ui,
    FieldTexts { label, hint }: FieldTexts<'_>,
    problem: Option<&str>,
    edit: impl FnOnce(&mut Ui) -> Response,
) -> Response {
    let response = form_row(ui, label, edit).accessible_name(label);
    form_note(ui, &response, hint, problem);
    ui.add_space(ui.tokens().sizes.card_gap);
    response
}

/// A check box with its note shown under it, which a tooltip would only
/// repeat. Screen readers hear the note as the box's description.
fn check_with_note(ui: &mut Ui, on: bool, label: &str, detail: &str) -> bool {
    let response = check_row(ui, on, label);
    let description = detail.to_owned();
    ui.ctx().accesskit_node_builder(response.id, |node| {
        node.set_description(description);
    });

    note(ui, detail);
    response.clicked()
}

/// The search over the groups of a dialog, named for screen readers.
pub(super) fn group_search(ui: &mut Ui, search: &mut String) {
    let name = i18n::text(ui.ctx(), "users-groups-search");
    text_field(
        ui,
        TextEdit::singleline(search)
            .hint_text(name.as_ref())
            .desired_width(f32::INFINITY)
            .align(egui::Align2::LEFT_CENTER),
    )
    .accessible_name(name);
}

/// Why a dialog's button waits while a plan runs, `None` while it may run.
fn busy_why(ctx: &Context, context: &PageContext<'_>) -> Option<Cow<'static, str>> {
    context.busy.then(|| i18n::text(ctx, "users-add-why-busy"))
}

pub fn note(ui: &mut Ui, text: &str) {
    let secondary = ui.tokens().secondary;
    ui.add(Label::new(rich(ui, text, Weight::Plain, SMALL, secondary)).wrap());
}

pub fn title(ui: &mut Ui, text: &str) {
    let color = ui.tokens().text;
    ui.label(rich(ui, text, Weight::SemiBold, BODY, color));
}
