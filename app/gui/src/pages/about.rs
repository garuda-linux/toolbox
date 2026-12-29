//! Every address is fixed here, so nothing from a catalog or a program
//! ever reaches the browser.

#[cfg(test)]
mod tests;

mod exorcist;
mod hero;

use egui::Ui;
use egui::accesskit::Role;
use toolbox_gui_kit::UiExt as _;
use toolbox_gui_kit::icons::{self, Icon};
use toolbox_gui_kit::widgets::{
    PropertyTexts, card, link_row_at_least, link_tile, property_list, property_text_rise, text_link,
};
use toolbox_plan::WebUrl;

use super::header::title_header;
use super::tiles::tiles_at_least;
use super::{PageContext, PageView};
use crate::i18n::Arg;
use crate::pages::heading;
use crate::{i18n, links};

pub const BUGS: WebUrl =
    WebUrl::from_static("https://gitlab.com/garuda-linux/applications/toolbox/-/issues");
pub const FORUM: WebUrl = WebUrl::from_static("https://forum.garudalinux.org/");
pub const GARUDA_WIKI: WebUrl = WebUrl::from_static("https://wiki.garudalinux.org/");
pub const ARCH_WIKI: WebUrl = WebUrl::from_static("https://wiki.archlinux.org/");
const WEBSITE: WebUrl = WebUrl::from_static("https://garudalinux.org");

/// The forum is under Community.
const HELP: [(&str, Icon, WebUrl); 3] = [
    ("about-help-wiki", icons::DOCUMENTATION, GARUDA_WIKI),
    ("about-help-arch-wiki", icons::DOCUMENTATION, ARCH_WIKI),
    (
        "about-help-status",
        icons::NETWORK_CONNECT,
        WebUrl::from_static("https://status.garudalinux.org"),
    ),
];

/// Garuda Linux on the web: text id, the id of its description, icon and
/// address.
const WEB: [(&str, &str, Icon, WebUrl); 6] = [
    (
        "about-web-start",
        "about-web-start-description",
        icons::INTERNET_WEB_BROWSER,
        WebUrl::from_static("https://start.garudalinux.org"),
    ),
    (
        "about-web-gitlab",
        "about-web-gitlab-description",
        icons::VCS_DIFF,
        WebUrl::from_static("https://gitlab.com/garuda-linux"),
    ),
    (
        "about-web-chaotic",
        "about-web-chaotic-description",
        icons::PACKAGE,
        WebUrl::from_static("https://aur.chaotic.cx"),
    ),
    (
        "about-web-searx",
        "about-web-searx-description",
        icons::GLOBE,
        WebUrl::from_static("https://searx.garudalinux.org"),
    ),
    (
        "about-web-vaultwarden",
        "about-web-vaultwarden-description",
        icons::SECURITY_HIGH,
        WebUrl::from_static("https://bitwarden.garudalinux.org"),
    ),
    (
        "about-web-donate",
        "about-web-donate-description",
        icons::GAMES_HIGHSCORES,
        WebUrl::from_static("https://garudalinux.org/donate"),
    ),
];

/// The community's places: text id, the id of its description and
/// address.
const COMMUNITY: [(&str, &str, WebUrl); 5] = [
    (
        "about-community-forum",
        "about-community-forum-description",
        FORUM,
    ),
    (
        "about-community-telegram",
        "about-community-telegram-description",
        WebUrl::from_static("https://garudalinux.org/telegram"),
    ),
    (
        "about-community-discord",
        "about-community-discord-description",
        WebUrl::from_static("https://garudalinux.org/discord"),
    ),
    (
        "about-community-mastodon",
        "about-community-mastodon-description",
        WebUrl::from_static("https://social.garudalinux.org"),
    ),
    (
        "about-community-bluesky",
        "about-community-bluesky-description",
        WebUrl::from_static("https://bsky.app/profile/garudalinux.org"),
    ),
];

const SIDE_BY_SIDE: f32 = 640.0;
const TILE_WIDTH: f32 = 280.0;
/// The taller top card's height of the last pass.
const TOP_CARDS: &str = "toolbox_gui::about::top_cards";

#[derive(Clone, Copy, Debug, Default)]
pub struct AboutPage {
    exorcist: bool,
}

impl PageView for AboutPage {
    fn header(&mut self, ui: &mut Ui, _context: &PageContext<'_>) -> bool {
        title_header(ui, "page-about", "page-about-subtitle");
        true
    }

    fn ui(&mut self, ui: &mut Ui, context: &PageContext<'_>) {
        let _ui = tracing::trace_span!("about ui").entered();
        hero::show(ui, context);
        ui.add_space(ui.tokens().sizes.section_gap);

        let called = &mut self.exorcist;
        if ui.available_width() >= SIDE_BY_SIDE {
            // Both cards take the taller one's height of the last pass, so
            // the pair ends on one line.
            let id = egui::Id::unique(TOP_CARDS);
            let tallest = ui.data(|data| data.get_temp::<f32>(id)).unwrap_or(0.0);
            let drawn = ui.columns(2, |columns| {
                let [left, right] = columns else {
                    return 0.0;
                };

                // The scope measures the content alone, so the pair also
                // shrinks again, after a language change for example.
                let facts = card(left, |column| {
                    column.set_min_height(tallest);
                    column.scope(facts).response.rect.height()
                });

                let help = card(right, |column| {
                    column.set_min_height(tallest);
                    column
                        .scope(|column| help(column, called, tallest))
                        .response
                        .rect
                        .height()
                });

                facts.inner.max(help.inner)
            });

            // Any change counts: at two pixels per point one pixel is half a
            // point. The measure ignores the minimum height, so the next
            // pass settles.
            if (drawn - tallest).abs() > f32::EPSILON {
                ui.data_mut(|data| data.insert_temp(id, drawn));

                ui.ctx().request_repaint();
            }
        } else {
            card(ui, facts);
            ui.add_space(ui.tokens().sizes.card_gap);
            card(ui, |ui| help(ui, called, 0.0));
        }

        ui.add_space(ui.tokens().sizes.section_gap);
        link_tiles(ui, "about-web", WEB);
        ui.add_space(ui.tokens().sizes.section_gap);
        let community =
            COMMUNITY.map(|(id, description, url)| (id, description, icons::DIALOG_MESSAGES, url));

        link_tiles(ui, "about-community", community);

        if self.exorcist {
            self.exorcist = exorcist::show(ui.ctx());
        }
    }
}

/// The credits and the legal facts.
fn facts(ui: &mut Ui) {
    let ctx = ui.ctx().clone();
    let text = |id: &str| i18n::text(&ctx, id);
    let copy = |label: &str| {
        i18n::text_with(&ctx, "common-copy-value", &[("label", Arg::from(label))]).into_owned()
    };

    let copied = text("common-copied");

    let texts = PropertyTexts {
        copy: &copy,
        copied: &copied,
    };

    let (licence, made_by, bugs, website) = (
        text("about-licence"),
        text("about-made-by"),
        text("about-bugs"),
        text("about-website"),
    );

    let (licence_value, made_by_value) = (text("about-licence-value"), text("about-made-by-value"));
    let tracker = text("about-bugs-link");
    let (issues, home) = (BUGS, WEBSITE);
    let padding = ui.tokens().sizes.card_padding;
    egui::Frame::new().inner_margin(padding).show(ui, |ui| {
        property_list(ui, Some(texts), |list| {
            list.ends_card();
            list.row(&licence, &licence_value);
            list.row(&made_by, &made_by_value);
            list.row_with(&bugs, Some(issues.as_str()), |row| {
                address(row, &tracker, &issues);
            });
            list.row_with(&website, Some(home.as_str()), |row| {
                address(row, "garudalinux.org", &home);
            });
        });
    });
}

fn address(ui: &mut Ui, text: &str, url: &WebUrl) {
    if text_link(ui, text, text).clicked() {
        links::open(ui.ctx(), url);
    }
}

/// The help rows. Beside the facts they share `tallest`, the card's height,
/// so they space out as the facts do instead of leaving a band below.
/// A fact row is its line plus half the gap between facts, so the help rows
/// take that pitch to line up with the facts beside them.
fn help(ui: &mut Ui, called: &mut bool, tallest: f32) {
    let ctx = ui.ctx().clone();
    let sizes = ui.tokens().sizes;
    let padding = f32::from(sizes.card_padding.top);
    let edge = padding - sizes.control_gap / 2.0 - property_text_rise(ui);
    let rows = f32::from(u8::try_from(HELP.len() + 1).unwrap_or(u8::MAX));
    let least = edge.mul_add(-2.0, tallest) / rows;
    let margin = egui::Margin {
        top: 0,
        bottom: 0,
        ..sizes.list_padding
    };

    egui::Frame::new().inner_margin(margin).show(ui, |ui| {
        ui.add_space(edge);
        for (id, icon, url) in HELP {
            let text = i18n::text(&ctx, id);
            if link_row_at_least(ui, icon, &text, Role::Link, least).clicked() {
                links::open(&ctx, &url);
            }
        }

        let exorcist = i18n::text(&ctx, "about-exorcist");
        if link_row_at_least(ui, icons::DRAW_CROSS, &exorcist, Role::Button, least).clicked() {
            *called = true;
        }

        ui.add_space(edge);
    });
}

fn link_tiles(
    ui: &mut Ui,
    heading_id: &str,
    entries: impl IntoIterator<Item = (&'static str, &'static str, Icon, WebUrl)>,
) {
    let ctx = ui.ctx().clone();
    heading(ui, heading_id);
    tiles_at_least(ui, None, TILE_WIDTH, |ui, width| {
        for (id, description, icon, url) in entries {
            let title = i18n::text(&ctx, id);
            let description = i18n::text(&ctx, description);
            if link_tile(ui, icon, &title, &description, width).clicked() {
                links::open(&ctx, &url);
            }
        }
    });
}
