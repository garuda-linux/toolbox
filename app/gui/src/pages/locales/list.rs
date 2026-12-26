use std::sync::Arc;

use egui::text::LayoutJob;
use egui::{Context, Id, Label, Ui, vec2};
use toolbox_core::features::locales::view::locales;
use toolbox_core::features::locales::{Filter, LocaleRow, found, pick};
use toolbox_core::features::toggles::shown::Control;
use toolbox_gui_kit::fonts::{self, BODY, SMALL, Weight};
use toolbox_gui_kit::row_cache::{RowCache, Same};
use toolbox_gui_kit::tokens;
use toolbox_gui_kit::widgets::{
    ListItem, RowHeights, RowList, RowState, Tone, Wrap, highlighted, push_height, rich,
    split_row_height, split_row_in, status_dot, text_block_height,
};
use toolbox_plan::LocaleEntry;

use crate::command::LocaleCommand;
use crate::i18n;
use crate::i18n::Arg;
use crate::pages::PageContext;
use crate::pages::rows::{Look, SWITCH_WIDTH};
use crate::pages::toggles::control::{self, Setting};

/// One locale as the list shows it, its texts made once.
#[derive(Debug)]
pub struct LocaleItem {
    /// The `locale.gen` line, unique in the list.
    key: String,
    title: String,
    detail: Arc<LayoutJob>,
    on: bool,
    queued: bool,
    entry: LocaleEntry,
}

pub struct Line<'a> {
    pub title: &'a str,
    /// Cut to the rows' height, made with the rows.
    pub detail: &'a Arc<LayoutJob>,
    /// The state in words, none for a switch, which shows it.
    pub status: Option<(&'static str, Tone)>,
    pub queued: Option<&'static str>,
}

/// What the search and the chips keep of the locales.
#[derive(Debug)]
pub struct Listed {
    pub items: Vec<LocaleItem>,
    /// How many locales the search finds with both chips off.
    pub found: usize,
}

pub type Rows = RowCache<(bool, bool, Same<toolbox_state::Snapshot>, u64, Look), Listed>;

impl ListItem for LocaleItem {
    fn key(&self) -> &str {
        &self.key
    }

    fn name(&self) -> &str {
        &self.title
    }
}

/// The control at the end of a row and what it shows.
#[derive(Clone, Copy, Debug)]
pub(super) struct RowControl {
    pub(super) control: Control,
    pub(super) setting: Setting,
    pub(super) on: bool,
}

pub fn rows(ui: &Ui, context: &PageContext<'_>, filter: &Filter, cache: &mut Rows) -> Arc<Listed> {
    let rest = (
        filter.utf8_only,
        filter.enabled_only,
        Same::of(context.snapshot),
        context.revision,
        Look::of(ui),
    );

    cache.get(&[&filter.search], rest, || {
        let rows = locales(context.snapshot, context.changes);
        let items = pick(&rows, filter)
            .into_iter()
            .map(|row| item(ui, row))
            .collect();

        Listed {
            items,
            found: found(&rows, filter),
        }
    })
}

/// The language with its territory, or the code of a locale without a name.
fn title(ctx: &Context, row: &LocaleRow) -> String {
    let language = row.name.as_ref().map_or("", |name| name.language.as_str());
    let territory = row.name.as_ref().map_or("", |name| name.territory.as_str());
    if language.is_empty() {
        row.entry.locale.as_str().to_owned()
    } else if territory.is_empty() {
        language.to_owned()
    } else {
        let names = [
            ("language", Arg::from(language)),
            ("territory", Arg::from(territory)),
        ];

        i18n::text_with(ctx, "locales-title-territory", &names).into_owned()
    }
}

fn item(ui: &Ui, row: &LocaleRow) -> LocaleItem {
    let ctx = ui.ctx();
    let code = row.entry.locale.as_str();

    // A code such as en_US.UTF-8 already names its charset.
    let charset = row
        .unnamed_charset()
        .filter(|charset| !code.contains(charset));

    let detail_id = match (charset.is_some(), row.system) {
        (true, true) => "locales-detail-system",
        (true, false) => "locales-detail",
        (false, true) => "locales-detail-code-system",
        (false, false) => "locales-detail-code",
    };

    let detail = i18n::text_with(
        ctx,
        detail_id,
        &[
            ("code", Arg::from(code)),
            ("charset", Arg::from(charset.unwrap_or_default())),
        ],
    );

    LocaleItem {
        key: row.text.clone(),
        title: title(ctx, row),
        detail: cut_detail(ui, &detail),
        on: row.is_on(),
        queued: row.queued.is_some(),
        entry: row.entry.clone(),
    }
}

/// Cut to the one line the rows have room for. The tooltip keeps the whole.
pub(super) fn cut_detail(ui: &Ui, detail: &str) -> Arc<LayoutJob> {
    let font = fonts::font(ui.style(), Weight::Plain, SMALL);
    let secondary = tokens::current(ui.ctx()).secondary;
    Arc::new(control::cut_to(
        highlighted(ui, detail, "", font, secondary),
        1,
    ))
}

/// The rows of either list: a title, one line of detail and a button.
pub(super) fn heights(ui: &Ui) -> RowHeights {
    let button = vec2(control::button_width(ui), push_height(ui));
    RowHeights::Fixed(split_row_height(ui, text_block_height(ui, 1), button))
}

pub fn show(ui: &mut Ui, context: &PageContext<'_>, items: &[LocaleItem]) {
    let name = i18n::text(ui.ctx(), "locales-list");
    RowList::new("locales", &name, heights(ui))
        .show(ui, items, |ui, item, state| row(ui, context, item, state));
}

fn row(ui: &mut Ui, context: &PageContext<'_>, item: &LocaleItem, state: &RowState) {
    let line = Line {
        title: &item.title,
        detail: &item.detail,
        status: None,
        queued: item.queued.then_some(if item.on {
            "toggles-turns-on"
        } else {
            "toggles-turns-off"
        }),
    };

    control_row(
        ui,
        context,
        state,
        &line,
        RowControl {
            control: Control::Switch,
            setting: Setting::Switch,
            on: item.on,
        },
        || LocaleCommand::Toggle {
            entry: item.entry.clone(),
            on: toolbox_plan::Toggle::from_on(!item.on),
        },
    );
}

/// A row of either list with `control` at its end, showing `on`, or the
/// button that takes a queued change back. A click sends what `flip` makes.
pub(super) fn control_row(
    ui: &mut Ui,
    context: &PageContext<'_>,
    state: &RowState,
    line: &Line<'_>,
    RowControl {
        control,
        setting,
        on,
    }: RowControl,
    flip: impl FnOnce() -> LocaleCommand,
) {
    let takes_back = line.queued.is_some() && setting == Setting::Button;
    let control = if takes_back {
        Control::TakeBack
    } else {
        control
    };

    let shown = control::Shown {
        control,
        on,
        title: line.title,
        enabled: true,
        unknown: false,
        setting,
    };

    let width = match setting {
        Setting::Switch => SWITCH_WIDTH,
        Setting::Button => control::button_width(ui),
    };

    if line_row(ui, state.row, line, width, |ui| {
        control::show(ui, shown, state)
    }) {
        context.commands.send(flip());
    }
}

/// A line with its words and the control `right` draws at the end.
fn line_row(
    ui: &mut Ui,
    row: Id,
    line: &Line<'_>,
    width: f32,
    right: impl FnOnce(&mut Ui) -> bool,
) -> bool {
    let ctx = ui.ctx().clone();
    let mut picked = false;
    split_row_in(
        ui,
        row,
        width,
        |ui| {
            let tokens = tokens::current(&ctx);
            toolbox_gui_kit::widgets::title_line(ui, Wrap::OneLine, |ui| {
                ui.add(
                    Label::new(rich(ui, line.title, Weight::SemiBold, BODY, tokens.text))
                        .truncate(),
                );
                let queued = line.queued.map(|queued| (queued, Tone::Accent));
                for (word, tone) in line.status.into_iter().chain(queued) {
                    status_dot(ui, &i18n::text(&ctx, word), tone);
                }
            });

            ui.add(Label::new(Arc::clone(line.detail)).wrap());
        },
        |ui| picked = right(ui),
    );

    picked
}
