use std::borrow::Cow;

use egui::{Key, Label, Ui};
use toolbox_core::features::users::rows::UserRow;
use toolbox_core::features::users::view::LockAction;
use toolbox_gui_kit::UiExt as _;
use toolbox_gui_kit::fonts::{BODY, SMALL, Weight};
use toolbox_gui_kit::widgets::{
    ButtonKind, RowHeights, RowState, Tone, Wrap, icon_button_width, line, menu_item,
    named_pill_button, pill_width, push_height, rich, row_height, row_menu, split_row_in,
    status_dot, status_dot_width, text_block_height_with, title_beside, title_line,
};
use toolbox_plan::Toggle;

use super::dialogs::{Dialog, Edit, Membership, PasswordForm, RemoveUser};
use super::texts;
use crate::command::{UserEdit, UsersCommand};
use crate::i18n;
use crate::i18n::Arg;
use crate::pages::PageContext;
use crate::pages::rows::action_name;
use crate::pages::rows::more::text_item;
use crate::users::Users;

const CONTROLS_WIDTH: f32 = toolbox_gui_kit::tokens::Sizes::DEFAULT.row_actions_narrow;

/// A full name cut below this shows hardly a letter, so it is left out. The
/// row's own name tells it to screen readers.
const FULL_NAME_LEAST: f32 = 48.0;

/// A row with one line of groups and its controls beside the text.
pub fn height(ui: &Ui) -> f32 {
    row_height(ui, text_block_height_with(ui, 2, push_height(ui)))
}

pub fn heights(ui: &Ui) -> RowHeights {
    RowHeights::Measured {
        estimate: height(ui),
    }
}

pub fn show(
    ui: &mut Ui,
    context: &PageContext<'_>,
    (row, state): (&UserRow, &RowState),
    dialog: &mut Option<Dialog>,
) {
    let focused = state.response.has_focus();
    let removing = row.queued.removal.is_some();
    if focused && row.editable && !removing && ui.input(|input| input.key_pressed(Key::Enter)) {
        *dialog = Some(Dialog::Edit(Edit::new(row)));
    }

    let reserved = if row.editable {
        controls_width(ui, removing)
    } else {
        root_note_width(ui)
    };

    split_row_in(
        ui,
        state.row,
        reserved,
        |ui| words(ui, context, row),
        |ui| controls(ui, context, (row, state), dialog),
    );
}

/// The width the controls take: the button of the row's state (Edit, or
/// Unqueue Removal for a row queued for removal), the gap and the ⋮ button.
/// A reservation for the widest text would push the text under the controls
/// on a narrow window.
pub(super) fn controls_width(ui: &Ui, removing: bool) -> f32 {
    let id = if removing { "users-keep" } else { "users-edit" };
    let button = pill_width(ui, &i18n::text(ui.ctx(), id));
    button + ui.tokens().sizes.control_gap + icon_button_width()
}

/// The width the note takes on one line, so it stays beside the text where
/// that has room, at most the column's.
fn root_note_width(ui: &Ui) -> f32 {
    let note = i18n::text(ui.ctx(), "users-root");
    let words = line(ui, &note, Weight::Regular, SMALL, ui.tokens().secondary);
    words.size().x.ceil().min(CONTROLS_WIDTH)
}

fn states(ui: &Ui, context: &PageContext<'_>, row: &UserRow) -> Vec<(Cow<'static, str>, Tone)> {
    let text = |id: &str| i18n::text(ui.ctx(), id);
    let locked = context.service::<Users>().locks().of(&row.user.name) == Some(Toggle::On);
    let queued = row.queued.count();

    [
        // Accent marks a queued change on every page, which this is not.
        row.current.then(|| (text("users-tag-you"), Tone::Neutral)),
        locked.then(|| (text("users-tag-locked"), Tone::Warning)),
        (!row.user.is_regular()).then(|| (text("users-tag-system"), Tone::Neutral)),
        (queued > 0).then(|| {
            let count = [("count", Arg::from(queued))];
            let words = i18n::text_with(ui.ctx(), "users-tag-queued", &count);
            (words, Tone::Accent)
        }),
    ]
    .into_iter()
    .flatten()
    .collect()
}

fn words(ui: &mut Ui, context: &PageContext<'_>, row: &UserRow) {
    let ctx = ui.ctx().clone();
    let tokens = ui.tokens();
    title_line(ui, Wrap::OneLine, |ui| {
        let title = rich(
            ui,
            row.user.name.as_str(),
            Weight::SemiBold,
            BODY,
            tokens.text,
        );

        let states = states(ui, context, row);
        let gap = ui.spacing().item_spacing.x;
        let beside = states
            .iter()
            .map(|(state, _)| gap + status_dot_width(ui, state))
            .sum();

        title_beside(ui, title, beside);
        let full_name = row.shown_full_name();
        let room = ui.available_width() - beside;
        if !full_name.is_empty() && room >= FULL_NAME_LEAST {
            let shown = rich(ui, full_name, Weight::Regular, BODY, tokens.secondary);
            ui.scope(|ui| {
                ui.set_max_width(room);
                ui.add(Label::new(shown).truncate());
            });
        }

        for (state, tone) in states {
            status_dot(ui, &state, tone);
        }
    });

    let not_set = i18n::text(&ctx, "users-not-set");
    let shell = Some(row.shown_shell()).filter(|shell| !shell.is_empty());
    let words = [
        ("uid", Arg::from(row.user.uid)),
        ("home", Arg::from(row.shown_home())),
        ("shell", Arg::from(shell.unwrap_or(&not_set))),
    ];

    let detail = i18n::text_with(&ctx, "users-detail", &words);
    super::detail_line(ui, &detail);
    let groups = texts::list(&ctx, row.groups.iter().map(toolbox_plan::Name::as_str));
    let groups = i18n::text_with(&ctx, "users-groups-line", &[("groups", Arg::from(&groups))]);
    super::detail_line(ui, &groups);
}

fn controls(
    ui: &mut Ui,
    context: &PageContext<'_>,
    (row, state): (&UserRow, &RowState),
    dialog: &mut Option<Dialog>,
) {
    let ctx = ui.ctx().clone();
    let text = |id: &str| i18n::text(&ctx, id);
    if !row.editable {
        let secondary = ui.tokens().secondary;
        let note = rich(ui, &text("users-root"), Weight::Regular, SMALL, secondary);

        // The controls lie in a row that never wraps, so a long
        // translation needs a width to wrap at.
        ui.vertical(|ui| {
            ui.set_max_width(root_note_width(ui));
            ui.add(Label::new(note).wrap());
        });
        return;
    }

    let more = i18n::text_with(
        &ctx,
        "users-more",
        &[("user", Arg::from(row.user.name.as_str()))],
    );

    row_menu(ui, state, &more, |ui| menu(ui, context, row, dialog));

    let name = &row.user.name;
    let asked = state.pressed();
    if row.queued.removal.is_some() {
        let label = text("users-keep");
        let keep_name = action_name(&ctx, &label, name.as_str());
        let keep = named_pill_button(ui, &label, ButtonKind::Soft, &keep_name);
        if keep.clicked() || asked {
            context.commands.send(UsersCommand::Keep(name.clone()));
        }
    } else {
        // Every row shows the same word, so each button names its account
        // for a screen reader.
        let user = [("user", Arg::from(name.as_str()))];
        let edit_name = i18n::text_with(&ctx, "users-edit-named", &user);
        let edit = named_pill_button(ui, &text("users-edit"), ButtonKind::Soft, &edit_name);
        if edit.clicked() || asked {
            *dialog = Some(Dialog::Edit(Edit::new(row)));
        }
    }
}

/// An account queued for removal gets no new password and no lock. A system account
/// gets neither a password nor an unlock, which would open a login to it.
fn menu(ui: &mut Ui, context: &PageContext<'_>, row: &UserRow, dialog: &mut Option<Dialog>) {
    let ctx = ui.ctx().clone();
    let text = |id: &str| i18n::text(&ctx, id);
    let name = &row.user.name;
    let removing = row.queued.removal.is_some();
    let person = row.user.is_regular();
    if person && !removing && text_item(ui, &text("users-password"), !context.busy) {
        *dialog = Some(Dialog::Password(PasswordForm::new(name.clone())));
        ui.close();
    }

    if person && !removing && !row.current {
        let known = context.service::<Users>().locks().of(name);
        let action = LockAction::of(row.queued.lock, known);
        let id = match action {
            Some(LockAction::Lock) => "users-lock",
            Some(LockAction::Unlock) => "users-unlock",
            Some(LockAction::UnqueueLock) => "users-unqueue-lock",
            Some(LockAction::UnqueueUnlock) => "users-unqueue-unlock",
            None => "users-lock-unknown",
        };

        let item = ui
            .enabled_ui(action.is_some(), |ui| menu_item(ui, &text(id)))
            .inner;

        if let (true, Some(action)) = (item.clicked(), action) {
            context.commands.send(UserEdit::SetLocked {
                user: name.clone(),
                lock: action.locked(),
            });
            ui.close();
        }
    }

    if menu_item(ui, &text("users-groups")).clicked() {
        *dialog = Some(Dialog::Groups(Membership::new(name.clone())));
        ui.close();
    }

    if person && !row.current && menu_item(ui, &text("users-remove")).clicked() {
        *dialog = Some(Dialog::Remove(RemoveUser {
            user: name.clone(),
            home: row.user.home_text().to_owned(),
            groups: row.groups.iter().cloned().collect(),
            delete_home: false,
        }));
        ui.close();
    }
}
