use std::borrow::Cow;
use std::collections::BTreeSet;

use egui::{Key, Label, Response, Ui};
use toolbox_catalog::ConfigEntry;
use toolbox_core::features::configs::{Action, ConfigKey, EntryKind, EntryRow, Row, rows};
use toolbox_gui_kit::fonts::{BODY, SMALL, Weight};
use toolbox_gui_kit::row_cache::RowCache;
use toolbox_gui_kit::widgets::{
    ButtonKind, ListItem, PillButton, RowHeights, RowList, RowState, SectionHeading, Wrap, card,
    empty_state, lock_mark, push_height, rich, row_height, skeleton_rows, split_row_in,
    text_block_height_with,
};
use toolbox_gui_kit::{UiExt as _, icons};
use toolbox_plan::EntryId;

use super::texts;
use crate::command::ConfigsCommand;
use crate::configs::Configs;
use crate::i18n;
use crate::i18n::Arg;
use crate::pages::PageContext;
use crate::pages::rows::more::{item, more};
use crate::pages::rows::{Look, action_name};
use crate::pages::search_empty::search_empty_state;

const CONTROLS_WIDTH: f32 = toolbox_gui_kit::tokens::Sizes::DEFAULT.row_actions_narrow;
/// Placeholder rows while the files are looked for.
const SKELETON_ROWS: usize = 5;

#[derive(Debug)]
pub struct Item {
    row: EntryRow,
    /// The key's text, made once with the rows, as the list asks for it
    /// every frame.
    key_text: String,
    name: String,
    /// The line under the path and the tooltip, made with the rows for the
    /// same reason.
    status: Cow<'static, str>,
    hint: String,
}

#[derive(Debug)]
pub struct Section {
    title: String,
    icon: String,
    items: Vec<Item>,
}

impl ListItem for Item {
    fn key(&self) -> &str {
        &self.key_text
    }

    fn name(&self) -> &str {
        &self.name
    }
}

/// Keyed by the configs' listing revision and the look besides the
/// search and the open folders.
pub type Rows = RowCache<(u64, Look), Vec<Section>>;

pub fn show(
    ui: &mut Ui,
    context: &PageContext<'_>,
    search: &mut String,
    expanded: &mut BTreeSet<EntryId>,
    cache: &mut Rows,
) {
    let ctx = ui.ctx().clone();
    let text = |id: &str| i18n::text(&ctx, id);
    let configs = context.service::<Configs>();
    let catalog = match configs.catalog() {
        Ok(catalog) => catalog,
        Err(problem) => {
            let (title, detail) = texts::unreadable(&ctx, problem);
            empty_state(ui, icons::HELP_ABOUT, &title, &detail);
            return;
        }
    };

    let Some(listing) = configs.listing() else {
        let name = text("configs-reading");
        let height = row_height(ui, text_block_height_with(ui, 2, push_height(ui)));
        card(ui, |ui| skeleton_rows(ui, SKELETON_ROWS, height, &name));
        return;
    };

    // The search first, so a search never passes for an open folder.
    let texts: Vec<&str> = core::iter::once(search.as_str())
        .chain(expanded.iter().map(EntryId::as_str))
        .collect();

    let rest = (configs.revision(), Look::of(ui));
    let sections = cache.get(&texts, rest, || {
        let _build = tracing::trace_span!("build rows").entered();
        sections(&ctx, rows(catalog, listing, expanded, search))
    });

    if sections.is_empty() {
        nothing(ui, search);
        return;
    }

    for section in sections.iter() {
        SectionHeading::new(&section.title).show(ui);
        ui.add_space(ui.tokens().sizes.heading_gap);
        let name = i18n::text_with(
            &ctx,
            "configs-list",
            &[("section", Arg::from(&section.title))],
        );

        let heights = RowHeights::Measured {
            estimate: row_height(ui, text_block_height_with(ui, 2, push_height(ui))),
        };

        RowList::new(("configs", &section.icon, &section.title), &name, heights).show(
            ui,
            &section.items,
            |ui, item, state| row(ui, context, item, state, expanded),
        );

        ui.add_space(ui.tokens().sizes.section_gap);
    }
}

fn nothing(ui: &mut Ui, search: &mut String) {
    let ctx = ui.ctx().clone();
    let text = |id: &str| i18n::text(&ctx, id);
    if search.is_empty() {
        empty_state(ui, icons::DOCUMENT_PREVIEW, &text("configs-none"), "");
        return;
    }

    if search_empty_state(ui, search, &text("configs-search-detail")) {
        search.clear();
    }
}

fn sections(ctx: &egui::Context, rows: Vec<Row>) -> Vec<Section> {
    let mut sections: Vec<Section> = Vec::new();
    for row in rows {
        let row = match row {
            Row::Section { id, title, icon } => {
                sections.push(Section {
                    title: catalog_text(ctx, id.as_str(), &title),
                    icon,
                    items: Vec::new(),
                });
                continue;
            }
            Row::Entry(row) => row,
        };

        let name = if is_child(&row) {
            row.name.clone()
        } else {
            catalog_text(ctx, row.key.entry.as_str(), &row.name)
        };

        if let Some(section) = sections.last_mut() {
            let status = texts::row_status(ctx, &row);
            section.items.push(Item {
                key_text: row.key.to_string(),
                hint: hover(ctx, &row, &status),
                row,
                name,
                status,
            });
        }
    }

    sections
}

fn row(
    ui: &mut Ui,
    context: &PageContext<'_>,
    item: &Item,
    state: &RowState,
    expanded: &mut BTreeSet<EntryId>,
) {
    let row = &item.row;
    let activated = state.toggle
        || (state.response.has_focus() && ui.input(|input| input.key_pressed(Key::Enter)));

    if !item.hint.is_empty() {
        state.response.clone().on_hover_text(&item.hint);
    }

    split_row_in(
        ui,
        state.row,
        CONTROLS_WIDTH,
        |ui| words(ui, item),
        |ui| {
            controls(ui, context, row, &item.name, activated, expanded);
        },
    );
}

fn words(ui: &mut Ui, item: &Item) {
    if !is_child(&item.row) {
        lines(ui, item);
        return;
    }

    // The files of an opened folder sit in from its title, so they read as
    // its contents and not as more files of the section.
    ui.horizontal_top(|ui| {
        ui.add_space(ui.spacing().indent);
        ui.vertical(|ui| lines(ui, item));
    });
}

/// Whether an edit from `row` ends in a password dialog. A file that is
/// only shown and a refused link save nothing.
fn asks_for_password(row: &EntryRow) -> bool {
    let edited = if row.is_folder() {
        !row.read_only
    } else {
        row.action() == Some(Action::Edit)
    };

    row.admin && edited
}

fn lines(ui: &mut Ui, item: &Item) {
    let ctx = ui.ctx().clone();
    let tokens = ui.tokens();
    let row = &item.row;
    toolbox_gui_kit::widgets::title_line(ui, Wrap::OneLine, |ui| {
        let title = rich(ui, &item.name, Weight::SemiBold, BODY, tokens.text);
        ui.add(Label::new(title).truncate());
        if asks_for_password(row) {
            lock_mark(ui, &i18n::text(&ctx, "configs-admin"));
        }

        if let EntryKind::Folder { expanded: _, count } = row.kind {
            let count = i18n::text_with(&ctx, "configs-files", &[("count", Arg::from(count))]);

            // A count is no state, so it takes no dot.
            let count = rich(ui, &count, Weight::Medium, SMALL, tokens.secondary);
            ui.add(Label::new(count).selectable(false));
        }
    });

    ui.add(Label::new(rich(ui, &row.path, Weight::Plain, SMALL, tokens.secondary)).truncate());

    // The reason a file is not edited is the one line worth reading in
    // full, so it wraps where the path is cut.
    if !item.status.is_empty() {
        let status = rich(ui, &item.status, Weight::Plain, SMALL, tokens.secondary);
        ui.add(Label::new(status).wrap());
    }
}

/// `activated` is Return or Space on the focused row.
fn controls(
    ui: &mut Ui,
    context: &PageContext<'_>,
    row: &EntryRow,
    name: &str,
    activated: bool,
    expanded: &mut BTreeSet<EntryId>,
) {
    let ctx = ui.ctx().clone();
    let key = &row.key;
    let folder = match row.kind {
        EntryKind::Folder {
            expanded: open,
            count: _,
        } => Some(open),
        EntryKind::File { action: _, link: _ } | EntryKind::Child { action: _ } => None,
    };

    // Files of the user can also open in the desktop's app. The menu
    // comes before the button, as on every page.
    let in_app = !row.admin && folder.is_none();
    if in_app || row.url.is_some() {
        more(ui, name, |ui| {
            if in_app && item(ui, "configs-open-in-app", true) {
                context.commands.send(ConfigsCommand::Open(key.clone()));
            }

            if let Some(url) = &row.url
                && item(ui, "configs-wiki-open", true)
            {
                crate::links::open(&ctx, url);
            }
        });
    }

    let clicked = if let Some(open) = folder {
        let id = if open {
            "configs-hide-files"
        } else {
            "configs-show-files"
        };

        row_button(ui, id, name).clicked()
    } else {
        action(ui, context, row, name)
    };

    if !(clicked || activated) {
        return;
    }

    let command = match (folder, row.action()) {
        (Some(_), _) => {
            if !expanded.remove(&key.entry) {
                expanded.insert(key.entry.clone());
            }

            return;
        }
        (None, Some(Action::Edit)) => {
            if !editable(context, key) {
                return;
            }

            ConfigsCommand::Edit(key.clone())
        }
        (None, Some(Action::View)) => ConfigsCommand::View(key.clone()),
        (None, None) => return,
    };

    context.commands.send(command);
}

fn action(ui: &mut Ui, context: &PageContext<'_>, row: &EntryRow, name: &str) -> bool {
    let (id, enabled) = match row.action() {
        Some(Action::Edit) => ("configs-edit", editable(context, &row.key)),
        Some(Action::View) => ("configs-view", true),
        None => return false,
    };

    ui.enabled_ui(enabled, |ui| row_button(ui, id, name))
        .inner
        .clicked()
}

fn row_button(ui: &mut Ui, id: &str, name: &str) -> Response {
    let label = i18n::text(ui.ctx(), id);
    let spoken = action_name(ui.ctx(), &label, name);
    PillButton::new(&label, ButtonKind::Soft)
        .named(&spoken)
        .show(ui)
}

/// Not while another plan runs.
fn editable(context: &PageContext<'_>, key: &ConfigKey) -> bool {
    context.service::<Configs>().editable(key) && !context.busy
}

const fn is_child(row: &EntryRow) -> bool {
    matches!(row.kind, EntryKind::Child { action: _ })
}

/// The link's target unless `status` names it already, then the
/// description.
fn hover(ctx: &egui::Context, row: &EntryRow, status: &str) -> String {
    let id = &row.key.entry;
    let description = row.description.as_deref().map(|description| {
        i18n::text_or(
            ctx,
            &format!("catalog-config-files-{id}-description"),
            description,
        )
    });

    let link = row
        .link()
        .map(|link| texts::link(ctx, link))
        .filter(|link| *link != status);

    link.into_iter()
        .chain(description)
        .collect::<Vec<_>>()
        .join("\n")
}

/// The name of `entry` in the user's language.
pub fn entry_name(ctx: &egui::Context, entry: &ConfigEntry) -> String {
    catalog_text(ctx, entry.id().as_str(), entry.name())
}

fn catalog_text(ctx: &egui::Context, id: &str, english: &str) -> String {
    i18n::text_or(ctx, &format!("catalog-config-files-{id}"), english).into_owned()
}
