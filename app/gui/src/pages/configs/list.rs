use std::borrow::Cow;
use std::collections::BTreeSet;

use egui::{Key, Label, Ui};
use toolbox_core::features::configs::{Action, ConfigKey, Row, RowKind, rows};
use toolbox_gui_kit::fonts::{BODY, SMALL, Weight};
use toolbox_gui_kit::row_cache::RowCache;
use toolbox_gui_kit::widgets::{
    ButtonKind, ListItem, RowHeights, RowList, RowState, SectionHeading, Wrap, card, empty_state,
    lock_mark, pill_button, push_height, rich, row_height, skeleton_rows, split_row_in,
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
use crate::pages::rows::Look;
use crate::pages::rows::more::{item, more};
use crate::pages::search_empty::search_empty_state;

const CONTROLS_WIDTH: f32 = toolbox_gui_kit::tokens::Sizes::DEFAULT.row_actions_narrow;
/// Placeholder rows while the files are looked for.
const SKELETON_ROWS: usize = 5;

#[derive(Debug)]
pub struct Item {
    row: Row,
    key: ConfigKey,
    /// The key's text, made once with the rows, as the list asks for it
    /// every frame.
    key_text: String,
    name: String,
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
    (search, expanded): (&mut String, &mut BTreeSet<EntryId>),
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
        SectionHeading::new(&section.title, "").show(ui);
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
            |ui, item, state| row(ui, context, (item, state), expanded),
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
        if let Some(id) = &row.section {
            sections.push(Section {
                title: catalog_text(ctx, id.as_str(), &row.name),
                icon: row.icon,
                items: Vec::new(),
            });
            continue;
        }

        let Some(key) = row.key.clone() else {
            continue;
        };

        let name = if row.kind == RowKind::Child {
            row.name.clone()
        } else {
            catalog_text(ctx, key.entry.as_str(), &row.name)
        };

        if let Some(section) = sections.last_mut() {
            section.items.push(Item {
                key_text: key.to_string(),
                key,
                row,
                name,
            });
        }
    }

    sections
}

fn row(
    ui: &mut Ui,
    context: &PageContext<'_>,
    (item, state): (&Item, &RowState),
    expanded: &mut BTreeSet<EntryId>,
) {
    let row = &item.row;
    let activated = state.toggle
        || (state.response.has_focus() && ui.input(|input| input.key_pressed(Key::Enter)));

    let hint = hover(ui.ctx(), row, &item.key);
    if !hint.is_empty() {
        state.response.clone().on_hover_text(hint);
    }

    split_row_in(
        ui,
        state.row,
        CONTROLS_WIDTH,
        |ui| words(ui, item),
        |ui| {
            controls(
                ui,
                context,
                (row, &item.key, &item.name),
                activated,
                expanded,
            );
        },
    );
}

fn words(ui: &mut Ui, item: &Item) {
    if item.row.kind != RowKind::Child {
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

fn lines(ui: &mut Ui, item: &Item) {
    let ctx = ui.ctx().clone();
    let tokens = ui.tokens();
    let row = &item.row;
    toolbox_gui_kit::widgets::title_line(ui, Wrap::OneLine, |ui| {
        let title = rich(ui, &item.name, Weight::SemiBold, BODY, tokens.text);
        ui.add(Label::new(title).truncate());
        if row.admin {
            lock_mark(ui, &i18n::text(&ctx, "configs-admin"));
        }

        if row.kind == RowKind::Folder {
            let count = i18n::text_with(&ctx, "configs-files", &[("count", Arg::from(row.count))]);

            // A count is no state, so it takes no dot.
            let count = rich(ui, &count, Weight::Medium, SMALL, tokens.secondary);
            ui.add(Label::new(count).selectable(false));
        }
    });

    ui.add(
        Label::new(rich(
            ui,
            &row.path,
            Weight::Regular,
            SMALL,
            tokens.secondary,
        ))
        .truncate(),
    );

    // The reason a file is not edited is the one line worth reading in
    // full, so it wraps where the path is cut.
    let status = texts::row_status(&ctx, row);
    if !status.is_empty() {
        ui.add(Label::new(rich(ui, &status, Weight::Regular, SMALL, tokens.secondary)).wrap());
    }
}

/// Return or Space on the focused row.
fn controls(
    ui: &mut Ui,
    context: &PageContext<'_>,
    (row, key, name): (&Row, &ConfigKey, &str),
    activated: bool,
    expanded: &mut BTreeSet<EntryId>,
) {
    let ctx = ui.ctx().clone();
    let text = |id: &str| i18n::text(&ctx, id);

    // Files of the user can also open in the desktop's app. The menu
    // comes before the button, as on every page.
    let in_app = !row.admin && row.kind != RowKind::Folder;
    if in_app || !row.url.is_empty() {
        more(ui, name, |ui| {
            if in_app && item(ui, "configs-open-in-app", true) {
                context.commands.send(ConfigsCommand::Open(key.clone()));
            }

            if !row.url.is_empty() && item(ui, "configs-wiki-open", true) {
                crate::links::open(&ctx, &row.url);
            }
        });
    }

    let clicked = if row.kind == RowKind::Folder {
        let id = if row.expanded {
            "configs-hide-files"
        } else {
            "configs-show-files"
        };

        pill_button(ui, &text(id), ButtonKind::Soft).clicked()
    } else {
        action(ui, context, row, key)
    };

    if !(clicked || activated) {
        return;
    }

    let command = match (row.kind, row.action) {
        (RowKind::Folder, _) => {
            if !expanded.remove(&key.entry) {
                expanded.insert(key.entry.clone());
            }

            return;
        }
        (RowKind::Section | RowKind::File | RowKind::Child, Some(Action::Edit)) => {
            if !editable(context, key) {
                return;
            }

            ConfigsCommand::Edit(key.clone())
        }
        (RowKind::Section | RowKind::File | RowKind::Child, Some(Action::View)) => {
            ConfigsCommand::View(key.clone())
        }
        (RowKind::Section | RowKind::File | RowKind::Child, None) => return,
    };

    context.commands.send(command);
}

fn action(ui: &mut Ui, context: &PageContext<'_>, row: &Row, key: &ConfigKey) -> bool {
    let (id, enabled) = match row.action {
        Some(Action::Edit) => ("configs-edit", editable(context, key)),
        Some(Action::View) => ("configs-view", true),
        None => return false,
    };

    let label = i18n::text(ui.ctx(), id);
    ui.enabled_ui(enabled, |ui| pill_button(ui, &label, ButtonKind::Soft))
        .inner
        .clicked()
}

/// Not while another plan runs.
fn editable(context: &PageContext<'_>, key: &ConfigKey) -> bool {
    context.service::<Configs>().editable(key) && !context.busy
}

fn hover(ctx: &egui::Context, row: &Row, key: &ConfigKey) -> String {
    let id = &key.entry;
    let description = if row.description.is_empty() {
        String::new()
    } else {
        i18n::text_or(
            ctx,
            &format!("catalog-config-files-{id}-description"),
            &row.description,
        )
        .into_owned()
    };

    let link = row
        .link
        .then(|| texts::link(ctx, row))
        .filter(|link| *link != texts::row_status(ctx, row));

    link.into_iter()
        .chain((!description.is_empty()).then_some(Cow::Owned(description)))
        .collect::<Vec<_>>()
        .join("\n")
}

fn catalog_text(ctx: &egui::Context, id: &str, english: &str) -> String {
    i18n::text_or(ctx, &format!("catalog-config-files-{id}"), english).into_owned()
}
