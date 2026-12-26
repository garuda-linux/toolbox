//! Garuda's and Arch's news in one list, newest first. Titles are the
//! sites' words, shown as plain text. A title opens its post only when the
//! link leads into its source's site.

use egui::{Align, Label, Layout, Ui, vec2};
use toolbox_gui_kit::fonts::{BODY, SMALL, Weight};
use toolbox_gui_kit::widgets::{
    MIN_TEXT_WIDTH, Place, Tone, card, card_row, large_heading, rich, split_row, tag, tag_width,
    text_link, wrapped_text_link,
};
use toolbox_gui_kit::{Loadable, UiExt as _};
use toolbox_news::{News, Post, Source};
use toolbox_plan::VariantArray as _;

use crate::i18n::Arg;
use crate::pages::PageContext;
use crate::{dates, i18n, links};

/// Home shows the newest few, the sites hold the rest.
const SHOWN: usize = 4;

/// Room for a date as `2026-11-04`.
const DATE_WIDTH: f32 = 96.0;

/// Room for the longer source tag, Garuda.
const SOURCE_WIDTH: f32 = 72.0;

/// Room for the two links beside the heading.
const LINKS_WIDTH: f32 = 240.0;

/// Nothing while the first read runs or when no copy exists: the news
/// is a nicety, Home does not warn about it.
pub fn show(ui: &mut Ui, context: &PageContext<'_>) {
    let Some(news) = context.home.news.and_then(Loadable::get) else {
        return;
    };

    if news.posts.is_empty() {
        return;
    }

    ui.add_space(ui.tokens().sizes.block_gap);
    heading(ui);
    ui.add_space(ui.tokens().sizes.card_gap);
    posts(ui, news);
}

fn heading(ui: &mut Ui) {
    let ctx = ui.ctx().clone();
    split_row(
        ui,
        LINKS_WIDTH,
        |ui| {
            let title = i18n::text(&ctx, "home-news");
            large_heading(ui, &title, 2);
        },
        |ui| {
            for &source in Source::VARIANTS {
                let text = i18n::text(&ctx, source_page_id(source));
                if text_link(ui, &text, &text).clicked() {
                    links::open(&ctx, &source.page());
                }
            }
        },
    );
}

const fn source_id(source: Source) -> &'static str {
    match source {
        Source::Garuda => "home-news-garuda",
        Source::Arch => "home-news-arch",
    }
}

const fn source_page_id(source: Source) -> &'static str {
    match source {
        Source::Garuda => "home-news-garuda-page",
        Source::Arch => "home-news-arch-page",
    }
}

fn posts(ui: &mut Ui, news: &News) {
    card(ui, |ui| {
        for (index, post) in news.posts.iter().take(SHOWN).enumerate() {
            card_row(ui, Place::at(index), |ui| row(ui, post));
        }
    });
}

/// The title stands beside the date and the source, or below them where
/// they would leave it no room for its words.
fn row(ui: &mut Ui, post: &Post) {
    let manual = post
        .manual
        .then(|| i18n::text(ui.ctx(), "home-news-manual"));

    let gap = ui.spacing().item_spacing.x;
    let after = manual
        .as_ref()
        .map_or(0.0, |manual| tag_width(ui, manual) + gap);

    let before = 2.0_f32.mul_add(gap, DATE_WIDTH + SOURCE_WIDTH);
    let room = ui.available_width() - before - after;
    if room >= MIN_TEXT_WIDTH {
        ui.horizontal(|ui| {
            day_and_source(ui, post);
            title(ui, post, room);
            manual_tag(ui, manual.as_deref());
        });
        return;
    }

    ui.horizontal_wrapped(|ui| {
        day_and_source(ui, post);
        manual_tag(ui, manual.as_deref());
    });
    title(ui, post, ui.available_width());
}

fn manual_tag(ui: &mut Ui, text: Option<&str>) {
    if let Some(text) = text {
        tag(ui, text, Tone::Warning);
    }
}

/// Cells of their own, so the titles line up whatever the source.
fn day_and_source(ui: &mut Ui, post: &Post) {
    let ctx = ui.ctx().clone();
    let day = post
        .published
        .map(|time| dates::day(&ctx, time))
        .unwrap_or_default();

    let height = ui.spacing().interact_size.y;
    let layout = Layout::left_to_right(Align::Center);
    let secondary = ui.tokens().secondary;
    ui.allocate_ui_with_layout(vec2(DATE_WIDTH, height), layout, |ui| {
        ui.set_min_width(DATE_WIDTH);
        ui.label(rich(ui, &day, Weight::Regular, SMALL, secondary));
    });

    let source = i18n::text(&ctx, source_id(post.source));
    ui.allocate_ui_with_layout(vec2(SOURCE_WIDTH, height), layout, |ui| {
        ui.set_min_width(SOURCE_WIDTH);
        tag(ui, &source, Tone::Neutral);
    });
}

fn title(ui: &mut Ui, post: &Post, room: f32) {
    let ctx = ui.ctx().clone();
    let link = post
        .link
        .as_ref()
        .filter(|link| link.as_str().starts_with(post.source.post_prefix()));

    if let Some(link) = link {
        let name = i18n::text_with(
            &ctx,
            "home-news-open",
            &[("title", Arg::from(post.title.as_str()))],
        );

        if wrapped_text_link(ui, post.title.as_str(), &name, room).clicked() {
            links::open(&ctx, link);
        }
    } else {
        let text = ui.tokens().text;
        let words = rich(ui, post.title.as_str(), Weight::Medium, BODY, text);
        let size = vec2(room, ui.spacing().interact_size.y);
        ui.allocate_ui_with_layout(size, Layout::left_to_right(Align::Center), |ui| {
            ui.add(Label::new(words).wrap());
        });
    }
}
