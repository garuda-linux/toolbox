use egui::{Context, Label, Ui};
use toolbox_gui_kit::UiExt as _;
use toolbox_gui_kit::fonts::{BODY, Weight};
use toolbox_gui_kit::widgets::{PropertyTexts, property_list, rich, wrapped_text_link};
use toolbox_plan::WebUrl;

use crate::i18n;
use crate::i18n::Arg;

#[derive(Debug)]
pub struct Fact {
    pub label: String,
    pub value: Value,
}

impl Fact {
    pub fn new(ctx: &Context, id: &str, value: Value) -> Self {
        Self {
            label: i18n::text(ctx, id).into_owned(),
            value,
        }
    }
}

#[derive(Debug)]
pub enum Value {
    Plain(String),
    /// A version, which someone may paste into a bug report.
    Copied(String),
    /// An address and the text that links to it, arrow included.
    Web(WebUrl, String),
}

/// The description in full above the facts, as the list cuts it.
pub fn description(ui: &mut Ui, text: &str) {
    if text.is_empty() {
        return;
    }

    ui.add(Label::new(rich(ui, text, Weight::Plain, BODY, ui.tokens().text)).wrap());
    ui.add_space(ui.tokens().sizes.card_gap);
}

pub fn grid(ui: &mut Ui, facts: &[Fact]) {
    let ctx = ui.ctx().clone();
    let copy = |label: &str| {
        i18n::text_with(&ctx, "common-copy-value", &[("label", Arg::from(label))]).into_owned()
    };

    let copied = i18n::text(&ctx, "common-copied");

    let texts = PropertyTexts {
        copy: &copy,
        copied: &copied,
    };

    property_list(ui, Some(texts), |list| {
        list.ends_card();
        for fact in facts {
            match &fact.value {
                Value::Plain(value) => list.row(&fact.label, value),
                Value::Copied(value) => list.row_copied(&fact.label, value),
                Value::Web(url, shown) => {
                    list.row_with(&fact.label, Some(url.as_str()), move |cell| {
                        let link =
                            wrapped_text_link(cell, shown, url.as_str(), cell.available_width());

                        if link.on_hover_text(url.as_str()).clicked() {
                            crate::links::open(cell.ctx(), url);
                        }
                    });
                }
            }
        }
    });
}

/// An address opens only when it is a [`WebUrl`], else it shows as plain
/// text. `shown` gives the words of the link.
pub fn web(address: &str, shown: impl FnOnce(&WebUrl) -> &str) -> Value {
    WebUrl::new(address).map_or_else(
        |_no_link| Value::Plain(address.to_owned()),
        |url| {
            let words = format!("{} ↗", shown(&url));
            Value::Web(url, words)
        },
    )
}
