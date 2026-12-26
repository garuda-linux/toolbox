//! Sets a user's password at once. The two fields live only here, and go
//! with the dialog when it closes.

use std::fmt;

use egui::{Context, Id, TextBuffer, Ui};
use toolbox_gui_kit::widgets::{ButtonKind, SecretText, forget_text};
use toolbox_plan::{InvalidPasswordError, MAX_PASSWORD_BYTES, Password, Toggle, UserName};

use super::{
    DialogKind, FieldTexts, Next, Prompt, busy_why, dialog, first_password_field, note,
    password_field,
};
use crate::command::UsersCommand;
use crate::i18n;
use crate::i18n::Arg;
use crate::pages::PageContext;
use crate::pages::users::texts;
use crate::users::Users;

/// One byte past the longest password, so a longer paste is cut to a text
/// the check calls too long instead of to a valid password.
const ROOM: usize = MAX_PASSWORD_BYTES + 1;

/// The dialog warns about a password with fewer characters.
const SHORT: usize = 8;

pub struct PasswordForm {
    user: UserName,
    pub(super) pair: PasswordPair,
}

impl fmt::Debug for PasswordForm {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PasswordForm")
            .field("user", &self.user)
            .finish_non_exhaustive()
    }
}

impl PasswordForm {
    pub fn new(user: UserName) -> Self {
        Self {
            user,
            pair: PasswordPair::default(),
        }
    }

    pub fn show(&mut self, ctx: &Context, context: &PageContext<'_>) -> Next {
        let user = self.user.as_str();
        let title = i18n::text_with(ctx, "users-password-title", &[("user", Arg::from(user))]);
        let confirm = i18n::text(ctx, "users-password-confirm");
        let ready = self.pair.agreed() && !context.busy;
        let why = busy_why(ctx, context);
        let locked = context.service::<Users>().locks().of(&self.user) == Some(Toggle::On);
        let pair = &mut self.pair;
        let (next, confirmed) = dialog(
            ctx,
            DialogKind::Password,
            Prompt {
                title: &title,
                confirm: &confirm,
                kind: ButtonKind::Primary,
                why: why.as_deref(),
                ready,
            },
            |ui| {
                note(ui, &i18n::text(ctx, "users-password-note"));
                if locked {
                    let named = [("user", Arg::from(user))];
                    note(ui, &i18n::text_with(ctx, "users-password-unlocks", &named));
                }

                ui.add_space(ui.spacing().item_spacing.y);
                pair.show(ui, ctx);
            },
        );

        if confirmed && let Some(password) = self.pair.password() {
            context.commands.send(UsersCommand::SetPassword {
                user: self.user.clone(),
                password,
            });
        }

        next
    }
}

/// A password and its repetition. A `Password` is built only when a field
/// changes and when the dialog confirms, as each one is another copy of
/// the text.
pub(super) struct PasswordPair {
    first: SecretText,
    second: SecretText,
    check: Check,
    fields: Vec<Id>,
}

/// What is wrong with each field. Nothing is set where nothing is wrong or
/// nothing was typed yet.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Check {
    agreed: bool,
    first: Option<InvalidPasswordError>,
    second: bool,
    short: bool,
}

impl PasswordPair {
    pub fn show(&mut self, ui: &mut Ui, ctx: &Context) {
        let first_label = i18n::text(ctx, "users-field-password");
        let second_label = i18n::text(ctx, "users-field-repeat");
        let first_problem = self
            .check
            .first
            .map(|problem| texts::password_problem(ctx, problem));

        let second_problem = self.check.second.then(|| texts::mismatch(ctx));
        let short = if self.check.short {
            i18n::text(ctx, "users-password-short")
        } else {
            "".into()
        };

        let first = first_password_field(
            ui,
            FieldTexts {
                label: &first_label,
                hint: &short,
            },
            &mut self.first,
            first_problem.as_deref(),
            self.fields.last().copied(),
        );

        let second = password_field(
            ui,
            &second_label,
            &mut self.second,
            second_problem.as_deref(),
        );

        if first.changed() || second.changed() {
            self.check = check(self.first.as_str(), self.second.as_str());
        }

        for id in [first.id, second.id] {
            if !self.fields.contains(&id) {
                self.fields.push(id);
            }
        }
    }

    pub(super) const fn agreed(&self) -> bool {
        self.check.agreed
    }

    pub fn texts(&self) -> (&str, &str) {
        (self.first.as_str(), self.second.as_str())
    }

    pub fn password(&self) -> Option<Password> {
        self.check
            .agreed
            .then(|| Password::for_account(self.first.as_str().to_owned()).ok())
            .flatten()
    }

    /// Drops the text and what egui kept of both fields.
    pub fn forget(&mut self, ctx: &Context) {
        for id in self.fields.drain(..) {
            forget_text(ctx, id);
        }

        TextBuffer::clear(&mut self.first);
        TextBuffer::clear(&mut self.second);
        self.check = Check::default();
    }
}

impl Default for PasswordPair {
    fn default() -> Self {
        Self {
            first: SecretText::with_room(ROOM),
            second: SecretText::with_room(ROOM),
            check: Check::default(),
            fields: Vec::new(),
        }
    }
}

fn check(first: &str, second: &str) -> Check {
    let valid = Password::for_account(first.to_owned());
    let differ = first != second;
    Check {
        agreed: valid.is_ok() && !differ,
        first: valid.err().filter(|_| !first.is_empty()),
        second: differ && !second.is_empty(),
        short: (1..SHORT).contains(&first.chars().count()),
    }
}
