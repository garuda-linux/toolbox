//! What stands above and below a guide page: its path with the button to
//! the app's page, and the links to the pages before and after it. Each
//! pair shares a line that has the room, else it takes two.

use std::borrow::Cow;

use egui::{Align, Layout, RichText, TextStyle, TextWrapMode, Ui, WidgetText};
use toolbox_gui_kit::UiExt as _;
use toolbox_gui_kit::fonts::{BODY, SMALL, Weight};
use toolbox_gui_kit::widgets::{ButtonKind, PillButton, pill_width, rich, wrapped_text_link};
use toolbox_guide::{Guide, Link, Page};

use crate::command::UiCommand;
use crate::i18n;
use crate::i18n::Arg;
use crate::page::PageId;
use crate::pages::PageContext;

struct Neighbour<'guide> {
    text: Cow<'static, str>,
    page: &'guide Page,
    width: f32,
}

impl<'guide> Neighbour<'guide> {
    fn new(ui: &Ui, id: &'static str, page: &'guide Page) -> Self {
        let text = i18n::text_with(ui.ctx(), id, &[("page", Arg::from(&page.title))]);
        let words = rich(ui, &text, Weight::Medium, BODY, ui.tokens().accent_text);
        Self {
            width: line_width(ui, words),
            text,
            page,
        }
    }

    fn show(&self, ui: &mut Ui, jump: &mut Option<Link>) {
        let width = ui.available_width();
        if wrapped_text_link(ui, &self.text, &self.text, width).clicked() {
            *jump = Some(Link::Page {
                file: self.page.file.clone(),
                anchor: None,
            });
        }
    }
}

pub(super) fn top_line(ui: &mut Ui, page: &Page, context: &PageContext<'_>) {
    let tokens = ui.tokens();
    let trail = toolbox_guide::embedded().part_of(&page.file).map_or_else(
        || page.title.clone(),
        |part| format!("{part} › {}", page.title),
    );

    let trail = rich(ui, &trail, Weight::Plain, SMALL, tokens.secondary);
    match PageId::of_guide_file(&page.file) {
        Some(target) => {
            let name = i18n::text(ui.ctx(), target.text_id());
            let page_name = [("page", Arg::from(&name))];
            let label = i18n::text_with(ui.ctx(), "guide-open-page", &page_name);
            let widths = [line_width(ui, trail.clone()), pill_width(ui, &label)];

            if on_one_line(ui, widths) {
                ui.horizontal(|ui| {
                    ui.label(trail);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        open_button(ui, &label, target, context);
                    });
                });
            } else {
                ui.horizontal(|ui| ui.label(trail));
                open_button(ui, &label, target, context);
            }
        }
        None => _ = ui.horizontal(|ui| ui.label(trail)),
    }

    ui.add_space(tokens.sizes.card_gap);
}

fn open_button(ui: &mut Ui, label: &str, target: PageId, context: &PageContext<'_>) {
    if PillButton::new(label, ButtonKind::Soft)
        .named(label)
        .show(ui)
        .clicked()
    {
        context.commands.send(UiCommand::Navigate(target));
    }
}

pub(super) fn neighbours(ui: &mut Ui, guide: &Guide, page: &Page, jump: &mut Option<Link>) {
    ui.add_space(ui.tokens().sizes.section_gap);
    ui.separator();

    let before = guide
        .previous(&page.file)
        .map(|other| Neighbour::new(ui, "guide-previous", other));

    let after = guide
        .next(&page.file)
        .map(|other| Neighbour::new(ui, "guide-next", other));

    let widths = [&before, &after].map(|link| link.as_ref().map_or(0.0, |link| link.width));
    if on_one_line(ui, widths) {
        ui.horizontal(|ui| {
            if let Some(link) = &before {
                link.show(ui, jump);
            }

            if let Some(link) = &after {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    link.show(ui, jump);
                });
            }
        });
    } else {
        for link in before.iter().chain(&after) {
            link.show(ui, jump);
        }
    }
}

fn on_one_line(ui: &Ui, widths: [f32; 2]) -> bool {
    let gap = ui.tokens().sizes.text_to_control;
    widths.iter().sum::<f32>() + gap <= ui.available_width()
}

fn line_width(ui: &Ui, text: RichText) -> f32 {
    WidgetText::from(text)
        .into_galley(
            ui,
            Some(TextWrapMode::Extend),
            f32::INFINITY,
            TextStyle::Body,
        )
        .size()
        .x
}
