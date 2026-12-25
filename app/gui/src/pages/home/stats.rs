//! The stat tiles under the greeting. Each shows one figure with its mark,
//! green while it is fine, and opens the Maintenance tab that acts on it.

use std::borrow::Cow;

use egui::accesskit::Role;
use egui::{Align, CursorIcon, Frame, Layout, Response, Sense, Ui, UiBuilder, WidgetInfo};
use toolbox_gui_kit::fonts::{SECTION, SMALL, Weight};
use toolbox_gui_kit::theme::CARD_RADIUS;
use toolbox_gui_kit::widgets::{
    Tone, focus_from_keyboard, light_rim, meter, rich, status_tile, tile_line,
};
use toolbox_gui_kit::{Loadable, UiExt as _, tokens};
use toolbox_services::home::Overview;
use toolbox_services::home::stats::{Figure, Standing, Stat, Tile, tiles};
use toolbox_system::HealthLevel;

use crate::command::MaintenanceCommand;
use crate::i18n;
use crate::i18n::Arg;
use crate::pages::PageContext;
use crate::pages::maintenance::Tab;
use crate::pages::tiles::tile_width;

/// Below this a tile cuts its figure, so the four take two lines.
const MIN_TILE_WIDTH: f32 = 180.0;

/// The tiles of the status read and the facts, unknown until each is read.
pub fn show(ui: &mut Ui, context: &PageContext<'_>, overview: Option<&Overview<'_>>) {
    let facts = context.home.facts.and_then(Loadable::get);
    let shown = tiles(overview, facts);

    let gap = ui.tokens().sizes.card_gap;
    let room = ui.available_width();
    let columns: u8 = if 4.0_f32.mul_add(MIN_TILE_WIDTH, 3.0 * gap) <= room {
        4
    } else {
        2
    };

    let width = tile_width(ui, f32::from(columns));

    // One row per line of tiles, each row top aligned, so a tile never
    // sits lower than its neighbour.
    ui.spacing_mut().item_spacing.y = gap;
    for line in shown.chunks(usize::from(columns)) {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for tile in line {
                if stat_tile(ui, tile, width).clicked() {
                    let tab = match tile.stat {
                        Stat::Health => Tab::Repairs,
                        Stat::Updates | Stat::Disk | Stat::LastUpdate => Tab::Common,
                    };

                    context.commands.send(MaintenanceCommand::Reveal(tab));
                }
            }
        });
    }
}

const fn stat_id(stat: Stat) -> &'static str {
    match stat {
        Stat::Updates => "home-stat-updates",
        Stat::Disk => "home-stat-disk",
        Stat::Health => "home-stat-health",
        Stat::LastUpdate => "home-stat-last-update",
    }
}

/// A link named by the tile's name and figure.
fn stat_tile(ui: &mut Ui, tile: &Tile, width: f32) -> Response {
    let ctx = ui.ctx().clone();
    let tokens = tokens::current(&ctx);
    let name = i18n::text(&ctx, stat_id(tile.stat));
    let value = figure(&ctx, tile);
    let tone = match tile.standing {
        // As red as the finding's own row below the tiles.
        Standing::Attention if has_errors(tile.figure) => Tone::Error,
        Standing::Fine => Tone::Success,
        Standing::Attention => Tone::Warning,
        Standing::Unknown => Tone::Neutral,
    };

    let rim = light_rim(tokens.card_edge);
    let response = ui
        .scope_builder(
            UiBuilder::new()
                .sense(Sense::click())
                .layout(Layout::top_down(Align::Min)),
            |ui| {
                let last = ui.response();
                let fill = if last.is_pointer_button_down_on() {
                    tokens.button_pressed
                } else if last.hovered() || focus_from_keyboard(ui, &last) {
                    tokens.button_hover
                } else {
                    tokens.card_glass
                };

                ui.set_width(width);
                Frame::new()
                    .fill(fill)
                    .stroke(rim)
                    .corner_radius(CARD_RADIUS)
                    .inner_margin(tokens.sizes.card_padding)
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.spacing_mut().item_spacing.y = tokens.sizes.tight_gap;
                        ui.horizontal(|ui| {
                            status_tile(ui, tone);
                            let name = rich(ui, &name, Weight::Medium, SMALL, tokens.secondary);
                            ui.add(egui::Label::new(name).truncate());
                        });

                        ui.add(
                            egui::Label::new(rich(ui, &value, Weight::Bold, SECTION, tokens.text))
                                .truncate(),
                        );

                        // Every tile keeps the bar's line, so the row stays even.
                        let warn = tile.standing == Standing::Attention;
                        meter(
                            ui,
                            tile.used,
                            if warn { Tone::Warning } else { Tone::Accent },
                        );
                    });
            },
        )
        .response;

    tile_line(ui, &response, response.rect);
    response.widget_info(|| WidgetInfo::labeled(Role::Link, true, format!("{name}: {value}")));
    if response.hovered() {
        ctx.set_cursor_icon(CursorIcon::PointingHand);
    }

    response
}

const fn has_errors(figure: Figure) -> bool {
    matches!(
        figure,
        Figure::Health(Some(HealthLevel::High | HealthLevel::Critical))
    )
}

fn figure(ctx: &egui::Context, tile: &Tile) -> Cow<'static, str> {
    match tile.figure {
        Figure::Unknown => i18n::text(ctx, "home-stat-unknown"),
        Figure::NotInstalled => i18n::text(ctx, "home-stat-not-installed"),
        Figure::Updates(0) => i18n::text(ctx, "home-stat-updates-none"),
        Figure::Updates(count) => i18n::text_with(
            ctx,
            "home-stat-updates-count",
            &[("count", Arg::from(count))],
        ),
        Figure::Free(bytes) => i18n::text_with(
            ctx,
            "home-stat-disk-free",
            &[("free", Arg::from(&i18n::size(ctx, bytes)))],
        ),
        Figure::Health(None) => i18n::text(ctx, "home-stat-health-fine"),
        Figure::Health(Some(level)) if level >= HealthLevel::High => {
            i18n::text(ctx, "home-stat-health-errors")
        }
        Figure::Health(Some(_)) => i18n::text(ctx, "home-stat-health-warnings"),
        Figure::Days(0) => i18n::text(ctx, "home-stat-last-update-today"),
        Figure::Days(days) => i18n::text_with(
            ctx,
            "home-stat-last-update-days",
            &[("days", Arg::from(days))],
        ),
    }
}
