//! The boot menu card: the default entry, remembering the last one, the
//! timeout and how the menu is built.

#[cfg(test)]
mod tests;

use std::borrow::Cow;
use std::sync::Arc;

use egui::{Align, Layout, Ui};
use toolbox_core::features::boot::FIRST_ENTRY;
use toolbox_core::features::boot::edit::Edit;
use toolbox_core::features::boot::view::{self, EntryRow, Page};
use toolbox_gui_kit::UiExt as _;
use toolbox_gui_kit::row_cache::{RowCache, Same};
use toolbox_gui_kit::widgets::{Place, Select, SpinTexts, Tone, card, no_banner, spin_field};
use toolbox_plan::{GrubKey, GrubTimeout, Toggle};
use toolbox_services::boot_menu::Menu;
use toolbox_system::MenuRead;
use toolbox_system::pkexec::Refusal;

use super::{heading, queued, send};
use crate::boot::Boot;
use crate::command::BootCommand;
use crate::i18n;
use crate::i18n::Arg;
use crate::pages::PageContext;
use crate::pages::rows::{Look, read_again_banner};
use crate::pages::setting_row::{Switch, Words, row, switch_row, wide_control};

/// The timeout's limits, in seconds.
pub(super) const TIMEOUT_MAX: u32 = 300;
/// The seconds a timeout gets when it turns from a mode into seconds.
pub(super) const FIRST_SECONDS: u32 = 5;
/// Room for the timeout's spin field, steppers and unit included.
const TIMEOUT_WIDTH: f32 = 120.0;
const TIMEOUT_CONTROL_WIDTH: f32 = 400.0;
const TIMEOUT_SELECT_WIDTH: f32 = 160.0;

/// The default entry's choices as entry and name, keyed by the shown default,
/// whether the menu lists the default, and the look.
pub type EntryRows = RowCache<(Same<Menu>, bool, Look), Vec<(String, String)>>;

pub fn show(ui: &mut Ui, context: &PageContext<'_>, page: &Page, entries: &mut EntryRows) {
    let ctx = ui.ctx().clone();
    heading(ui, "boot-menu");
    let menu = context.service::<Boot>().menu();
    if unread(menu) {
        unread_banner(ui, context, menu);
        ui.add_space(ui.tokens().sizes.card_gap);
    } else {
        no_banner(ui);
    }

    card(ui, |ui| {
        default_entry(ui, context, page, entries);
        remember(ui, context, page);
        timeout(ui, context, page);

        let changes = context.changes;
        let submenus = page.submenus();
        let queued_submenus = queued(&ctx, view::is_queued(changes, GrubKey::Submenus));
        if flipped(
            ui,
            "boot-submenus",
            "boot-submenus-detail",
            queued_submenus.as_deref(),
            submenus,
        ) {
            send(context, Edit::Submenus(Toggle::from_on(!submenus)));
        }

        let prober = page.os_prober();
        let queued_prober = queued(&ctx, view::is_queued(changes, GrubKey::OsProber));
        if flipped(
            ui,
            "boot-os-prober",
            "boot-os-prober-detail",
            queued_prober.as_deref(),
            prober,
        ) {
            send(context, Edit::OsProber(Toggle::from_on(!prober)));
        }
    });
}

/// A default the menu does not list comes first, so it still shows.
fn default_entry(ui: &mut Ui, context: &PageContext<'_>, page: &Page, entries: &mut EntryRows) {
    let ctx = ui.ctx().clone();
    let menu = context.service::<Boot>().menu();
    let changes = context.changes;
    let remembered = page.remember();
    let value = page.entry_value(menu.known());
    let listed = page.entry_listed(menu.known());
    let rest = (
        context.service::<Boot>().menu_identity(),
        listed,
        Look::of(ui),
    );

    let rows: Arc<Vec<(String, String)>> = entries.get(&[value.unwrap_or_default()], rest, || {
        let mut rows: Vec<(String, String)> = view::entries(menu.known())
            .into_iter()
            .map(|row| (row.entry.as_str().to_owned(), label(&ctx, &row)))
            .collect();

        if let Some(value) = value.filter(|_| !listed) {
            let shown = if menu.known().is_some() {
                i18n::text_with(&ctx, "boot-entry-unlisted", &[("entry", Arg::from(value))])
            } else {
                Cow::Borrowed(value)
            };

            rows.insert(0, (value.to_owned(), shown.into_owned()));
        }

        rows
    });

    let saved = !remembered && page.boots_saved_entry();
    let (description, placeholder) = match (remembered, saved) {
        (true, _) => ("boot-default-remembered", Some("boot-default-last")),
        (false, true) => ("boot-default-saved-detail", Some("boot-default-saved")),
        (false, false) if unread(menu) => ("boot-default-known", None),
        (false, false) => (state_id(menu), None),
    };

    let description = i18n::text(&ctx, description);
    let placeholder = placeholder.map(|id| i18n::text(&ctx, id));

    let title = i18n::text(&ctx, "boot-default");
    let tag = queued(&ctx, view::is_queued(changes, GrubKey::Default));
    let words = Words::new(&title)
        .description(&description)
        .queued(tag.as_deref());

    let width = wide_control(ui);
    row(ui, Place::First, &words, width, |ui| {
        let names: Vec<_> = rows.iter().map(|(_, name)| (name.as_str(), None)).collect();
        let current = rows
            .iter()
            .position(|(entry, _)| Some(entry.as_str()) == value);

        let enabled = !remembered && !rows.is_empty();
        let select = Select::new(&title, &names).width(width);
        let select = placeholder.as_deref().map_or_else(
            || select.selected(current),
            |placeholder| select.placeholder(placeholder),
        );

        let picked = ui.enabled_ui(enabled, |ui| select.show(ui)).inner;

        if let Some((entry, _)) = picked.value.and_then(|index| rows.get(index)) {
            send(context, Edit::Default(entry.clone()));
        }
    });
}

/// Switching it off keeps the shown default, else the first entry.
fn remember(ui: &mut Ui, context: &PageContext<'_>, page: &Page) {
    let ctx = ui.ctx().clone();
    let changes = context.changes;
    let menu = context.service::<Boot>().menu().known();
    let on = page.remember();
    let tag = queued(&ctx, view::is_queued(changes, GrubKey::SaveDefault));
    if !flipped(
        ui,
        "boot-remember",
        "boot-remember-detail",
        tag.as_deref(),
        on,
    ) {
        return;
    }

    let fallback = page.entry_value(menu).map_or_else(
        || {
            view::entries(menu).first().map_or_else(
                || FIRST_ENTRY.to_owned(),
                |row| row.entry.as_str().to_owned(),
            )
        },
        str::to_owned,
    );

    send(
        context,
        Edit::Remember {
            on: Toggle::from_on(!on),
            fallback,
        },
    );
}

/// Seconds or a menu that waits for a key, the two ways GRUB reads its
/// number.
fn timeout(ui: &mut Ui, context: &PageContext<'_>, page: &Page) {
    let ctx = ui.ctx().clone();
    let changes = context.changes;
    let seconds = page.timeout().unwrap_or_default().seconds();
    let description = if page.timeout().is_some() {
        i18n::text(&ctx, "boot-timeout-detail")
    } else {
        i18n::text(&ctx, "boot-timeout-unknown")
    };

    let modes = [
        (
            GrubTimeout::nearest(i64::from(FIRST_SECONDS)),
            i18n::text(&ctx, "boot-sdboot-timeout-seconds"),
        ),
        (
            GrubTimeout::WaitForKey,
            i18n::text(&ctx, "boot-sdboot-timeout-menu-force"),
        ),
    ];

    let names: Vec<_> = modes.iter().map(|(_, name)| (&**name, None)).collect();
    let is_current = |timeout: &GrubTimeout| timeout.seconds().is_some() == seconds.is_some();
    let title = i18n::text(&ctx, "boot-timeout");
    let tag = queued(&ctx, view::is_queued(changes, GrubKey::Timeout));
    let words = Words::new(&title)
        .description(&description)
        .queued(tag.as_deref());

    let (reserved, width) = timeout_widths(ui, seconds.is_some());
    row(ui, Place::Rest, &words, reserved, |ui| {
        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
            let picked = Select::new(&title, &names)
                .selected(modes.iter().position(|(timeout, _)| is_current(timeout)))
                .width(width)
                .show(ui)
                .value;

            let other = picked
                .and_then(|index| modes.get(index))
                .map(|(timeout, _)| *timeout)
                .filter(|timeout| !is_current(timeout));

            let wanted = match (other, seconds) {
                (Some(timeout), _) => Some(i64::from(timeout)),
                (None, Some(now)) => {
                    let mut value = now.min(TIMEOUT_MAX);
                    seconds_field(ui, &ctx, &mut value).then_some(i64::from(value))
                }
                (None, None) => None,
            };

            if let Some(wanted) = wanted {
                send(context, Edit::Timeout(wanted));
            }
        });
    });
}

/// The room a timeout row reserves and its dropdown's width: as wide as
/// the other dropdowns, unless the seconds need room beside it.
pub(super) fn timeout_widths(ui: &Ui, in_seconds: bool) -> (f32, f32) {
    if in_seconds {
        (TIMEOUT_CONTROL_WIDTH, TIMEOUT_SELECT_WIDTH)
    } else {
        let wide = wide_control(ui);
        (wide, wide)
    }
}

/// Why the menu could not be read, with Read again where a second read
/// can work.
pub(super) fn unread_banner(ui: &mut Ui, context: &PageContext<'_>, menu: &Menu) {
    let futile = matches!(
        menu,
        Menu::Read(MenuRead::Refused(Refusal::NoAgent | Refusal::HelperMissing))
    );

    let said = i18n::text(ui.ctx(), state_id(menu));
    if read_again_banner(ui, Tone::Warning, &said, !futile) {
        context.commands.send(BootCommand::Refresh);
    }
}

/// The text of a menu's state.
pub(super) const fn state_id(menu: &Menu) -> &'static str {
    match menu {
        Menu::NotAsked => "boot-default-not-asked",
        Menu::Loading => "boot-default-loading",
        Menu::Read(MenuRead::Known(_) | MenuRead::SdBoot(_)) => "boot-default-known",
        Menu::Read(MenuRead::Missing) => "boot-default-missing",
        Menu::Read(MenuRead::Refused(refusal)) => refusal_state_id(*refusal),
        Menu::Read(MenuRead::Unknown(_) | MenuRead::Unreadable(_) | MenuRead::Cancelled) => {
            "boot-default-unknown"
        }
    }
}

const fn refusal_state_id(refusal: Refusal) -> &'static str {
    match refusal {
        Refusal::Dismissed => "boot-default-dismissed",
        Refusal::Denied => "boot-default-denied",
        Refusal::NoAgent => "boot-default-no-agent",
        Refusal::HelperMissing => "boot-default-helper-missing",
        Refusal::Broken => "boot-default-broken",
    }
}

/// A menu that was asked for and not read. A missing one is no failure:
/// GRUB has not built it yet.
const fn unread(menu: &Menu) -> bool {
    matches!(
        menu,
        Menu::Read(
            MenuRead::Refused(_)
                | MenuRead::Unknown(_)
                | MenuRead::Unreadable(_)
                | MenuRead::Cancelled
        )
    )
}

/// Returns whether they changed.
pub(super) fn seconds_field(ui: &mut Ui, ctx: &egui::Context, value: &mut u32) -> bool {
    let texts = [
        "boot-timeout-seconds",
        "boot-timeout-unit",
        "boot-timeout-less",
        "boot-timeout-more",
    ]
    .map(|id| i18n::text(ctx, id));

    let [name, unit, less, more] = &texts;
    let spin = SpinTexts {
        salt: "boot-timeout",
        name,
        unit,
        less,
        more,
    };

    spin_field(ui, value, 0..=TIMEOUT_MAX, TIMEOUT_WIDTH, spin)
}

/// A row with a switch, titled `id` and described by `detail`.
/// Returns whether it was flipped.
pub(super) fn flipped(ui: &mut Ui, id: &str, detail: &str, queued: Option<&str>, on: bool) -> bool {
    let ctx = ui.ctx().clone();
    let title = i18n::text(&ctx, id);
    let description = i18n::text(&ctx, detail);
    let words = Words::new(&title).description(&description).queued(queued);

    switch_row(ui, Place::Rest, &words, Switch { on, enabled: true })
}

fn label(ctx: &egui::Context, row: &EntryRow) -> String {
    let Some(parent) = &row.parent else {
        return row.title.as_str().to_owned();
    };

    i18n::text_with(
        ctx,
        "boot-entry-in",
        &[
            ("title", Arg::from(row.title.as_str())),
            ("parent", Arg::from(parent.as_str())),
        ],
    )
    .into_owned()
}
