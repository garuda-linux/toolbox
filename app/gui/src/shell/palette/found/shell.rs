//! The palette's own rows: the pages, the shell's commands and the
//! Maintenance page's operations, tools and repairs.

use std::borrow::Cow;

use egui::Context;
use toolbox_core::features::search::Needle;
use toolbox_core::features::search::ranked::top;
use toolbox_gui_kit::icons;
use toolbox_plan::VariantArray as _;
use toolbox_services::i18n::{FALLBACK, text_in};

use super::{Look, Part, Pick, Row, Section, queue_shown};
use crate::command::{Command, MaintenanceCommand, Reveal, UiCommand};
use crate::i18n;
use crate::page::PageId;
use crate::page_ui::{PageLook as _, listed};
use crate::pages::{PageContext, maintenance};

pub(super) fn page_look(page: PageId) -> Look {
    Look::Glyph(page.icon())
}

/// The section and tile of a command. A command's glyph is the one its
/// meaning has elsewhere in the app, Help's the guide's.
fn command_look(command: UiCommand) -> (Section, Look) {
    let glyph = match command {
        UiCommand::Navigate(page) => return (Section::Pages, page_look(page)),
        UiCommand::Help => return (Section::Commands, page_look(PageId::Guide)),
        UiCommand::Apply => icons::colour::SYSTEM_SOFTWARE_INSTALL,
        UiCommand::ToggleSidebar => icons::SIDEBAR_COLLAPSE_LEFT,
        UiCommand::ToggleConsole => icons::UTILITIES_TERMINAL,
        UiCommand::OpenPalette | UiCommand::FocusSearch => icons::SYSTEM_SEARCH,
        UiCommand::ReviewChanges | UiCommand::ClearChanges => icons::VIEW_PIM_TASKS,
        UiCommand::ZoomIn => icons::ZOOM_IN,
        UiCommand::ZoomOut => icons::ZOOM_OUT,
        UiCommand::ZoomReset => icons::ZOOM_ORIGINAL,
        UiCommand::ReportBug => icons::INTERNET_WEB_BROWSER,
        UiCommand::Quit => icons::WINDOW_CLOSE,
    };

    (Section::Commands, Look::Glyph(glyph))
}

/// `shortcut` with the names the keys have on a keyboard of the language.
fn key_names(ctx: &Context, shortcut: &str) -> String {
    let named: Vec<Cow<'_, str>> = shortcut
        .split('+')
        .map(|key| match key {
            "Ctrl" => i18n::text(ctx, "key-ctrl"),
            "Enter" => i18n::text(ctx, "key-enter"),
            other => Cow::Borrowed(other),
        })
        .collect();

    named.join("+")
}

pub fn all(ctx: &Context, context: &PageContext<'_>) -> Vec<Row> {
    let pages = PageId::VARIANTS
        .iter()
        .copied()
        .filter(|page| listed(ctx, *page))
        .map(UiCommand::Navigate);

    // Reviewing has nothing to show while the queue is empty.
    let review = (!context.changes.is_empty()).then_some(UiCommand::ReviewChanges);
    let queue = queue_shown(ctx);

    pages
        .chain(UiCommand::actions())
        .chain(review)
        .filter(|command| *command != UiCommand::OpenPalette)
        .filter(|command| command.works_with(queue))
        .map(|command| {
            let (section, look) = command_look(command);
            Row {
                name: i18n::text(ctx, command.text_id()).into_owned(),
                detail: String::new(),
                shortcut: command
                    .shortcut()
                    .map(|shortcut| key_names(ctx, &ctx.format_shortcut(&shortcut))),
                section,
                look,
                pick: Pick::Run(command.into()),
            }
        })
        .collect()
}

pub fn found(ctx: &Context, context: &PageContext<'_>, needle: &Needle) -> [Option<Part>; 2] {
    let (pages, commands): (Vec<Row>, Vec<Row>) = all(ctx, context)
        .into_iter()
        .partition(|row| row.section == Section::Pages);

    let pages = pages.into_iter().filter_map(|row| {
        let Pick::Run(Command::Ui(UiCommand::Navigate(page))) = &row.pick else {
            return None;
        };

        let keywords = i18n::text_or(ctx, &format!("{}-keywords", page.text_id()), "");
        Some((needle.rank_action(&row.name, &keywords)?, row))
    });

    [
        top(pages, usize::MAX).map(Part::here),
        ranked(commands, needle),
    ]
}

/// The guide's pages, but not one named as the page of the app it is about,
/// which leads there with its Help. The guide's titles are English.
pub fn guide(needle: &Needle) -> Option<Part> {
    let named: Vec<_> = PageId::VARIANTS
        .iter()
        .map(|page| text_in(&FALLBACK, page.text_id()))
        .collect();

    let rows = toolbox_guide::embedded()
        .pages()
        .iter()
        .filter(|page| !named.iter().any(|name| *name == page.title))
        .map(|page| Row {
            name: page.title.clone(),
            detail: String::new(),
            shortcut: None,
            section: Section::Guide,
            look: page_look(PageId::Guide),
            pick: Pick::Run(Reveal::Guide(page.file.clone()).into()),
        });

    ranked(rows, needle)
}

pub fn maintenance(ctx: &Context, needle: &Needle) -> Option<Part> {
    let rows = maintenance::palette::entries()
        .into_iter()
        .filter_map(|(id, detail, tab)| {
            let name = i18n::text(ctx, id).into_owned();
            let text = detail
                .map(|text_id| i18n::text(ctx, text_id))
                .unwrap_or_default();

            let rank = needle.rank_action(&name, &text)?;
            let row = Row {
                name,
                detail: i18n::text(ctx, tab.text_id()).into_owned(),
                shortcut: None,
                section: Section::Maintenance,
                look: page_look(PageId::Maintenance),
                pick: Pick::Run(MaintenanceCommand::Reveal(tab).into()),
            };

            Some((rank, row))
        });

    top(rows, usize::MAX).map(Part::here)
}

fn ranked(rows: impl IntoIterator<Item = Row>, needle: &Needle) -> Option<Part> {
    let ranked = rows
        .into_iter()
        .filter_map(|row| needle.rank(&row.name).map(|rank| (rank, row)));

    top(ranked, usize::MAX).map(Part::here)
}
