//! The headings of pages and of their sections.

mod debug;
mod row;
mod toolbar;

use egui::{Label, Ui};
use row::Row;
use toolbar::trailing_gap;
pub use toolbar::{page_toolbar, toolbar_end_inset};

use super::layout::MIN_TEXT_WIDTH;
use super::page::{stash_purpose, strip_to_come};
use super::rich;
use crate::fonts::{BODY, PAGE_TITLE, SECTION, SMALL, Weight};
use crate::tokens;
use crate::widgets::heading::row::RowActions;

/// The least width of a page's search field, as its room shrinks to. It
/// holds the glyph, the hint and the clear button of the field.
pub const SEARCH_LEAST: f32 = 180.0;

/// Controls at a heading's right, drawn once it is laid out.
type Actions<'a> = Box<dyn FnOnce(&mut Ui) + 'a>;

/// A control's width in the row and what it draws.
type Control<'a> = (f32, Actions<'a>);

#[derive(Clone, Copy, Debug)]
pub struct SectionHeading<'a> {
    title: &'a str,
    detail: Option<&'a str>,
}

impl<'a> SectionHeading<'a> {
    #[must_use = "a heading does nothing until shown"]
    pub const fn new(title: &'a str) -> Self {
        Self {
            title,
            detail: None,
        }
    }

    /// A short text after the title, such as a count.
    #[must_use = "a heading does nothing until shown"]
    pub const fn detail(mut self, detail: &'a str) -> Self {
        self.detail = Some(detail);
        self
    }

    pub fn show(self, ui: &mut Ui) {
        let tokens = tokens::current(ui.ctx());
        ui.horizontal(|ui| {
            // `FormHeader` is DemiBold. Bold stands in, as SemiBold draws in the regular face.
            let title = ui.label(rich(ui, self.title, Weight::Bold, BODY, tokens.text));
            mark_heading(ui, &title, self.title, 2);

            if let Some(detail) = self.detail {
                ui.label(rich(ui, detail, Weight::Plain, SMALL, tokens.secondary));
            }
        });
    }
}

/// A page's toolbar row: its title, its purpose and the controls at either
/// end. The row is `toolbar_height` tall and centres its title and controls.
///
/// The purpose is drawn at the top of the body ([`stash_purpose`]), so it
/// scrolls with the page. The controls go under the title only when the
/// title would not fit beside them, or not in [`MIN_TEXT_WIDTH`].
#[must_use = "a header does nothing until shown"]
pub struct PageHeader<'a> {
    title: &'a str,
    purpose: &'a str,
    leading: Option<Control<'a>>,
    trailing: Option<Control<'a>>,
    trailing_inset: f32,
    toolbar: Option<Actions<'a>>,
}

impl<'a> PageHeader<'a> {
    #[must_use = "a header does nothing until shown"]
    pub const fn new(title: &'a str, purpose: &'a str) -> Self {
        Self {
            title,
            purpose,
            leading: None,
            trailing: None,
            trailing_inset: 0.0,
            toolbar: None,
        }
    }

    /// How far inside its rect the first trailing control paints, so the
    /// toolbar stands one group gap from what both paint. Unset, the gap
    /// is taken between the rects.
    #[must_use = "a header does nothing until shown"]
    pub const fn trailing_inset(mut self, inset: f32) -> Self {
        self.trailing_inset = inset;
        self
    }

    /// A control `width` wide at the row's left, before the title, as
    /// Kirigami's toolbar puts its back button.
    #[must_use = "a header does nothing until shown"]
    pub fn leading(mut self, width: f32, actions: impl FnOnce(&mut Ui) + 'a) -> Self {
        self.leading = Some(control(width, actions));
        self
    }

    /// Controls `width` wide at the row's right, such as tabs and Refresh.
    #[must_use = "a header does nothing until shown"]
    pub fn trailing(mut self, width: f32, actions: impl FnOnce(&mut Ui) + 'a) -> Self {
        self.trailing = Some(control(width, actions));
        self
    }

    /// The page's [`page_toolbar`], drawn where Tab reaches it in the order
    /// it is seen: between the title and the trailing controls, or after
    /// them on a row of its own.
    #[must_use = "a header does nothing until shown"]
    pub fn toolbar(mut self, toolbar: impl FnOnce(&mut Ui) + 'a) -> Self {
        self.toolbar = Some(Box::new(toolbar));
        self
    }

    pub fn show(self, ui: &mut Ui) {
        let tokens = tokens::current(ui.ctx());
        let (leading_width, leading) = split(self.leading);
        let (trailing_width, trailing) = split(self.trailing);
        let lead = if leading_width > 0.0 {
            leading_width + tokens.sizes.text_to_control
        } else {
            0.0
        };

        stash_purpose(ui.ctx(), self.purpose);

        let full = ui.available_width();
        let title_width = one_line_width(ui, self.title);
        let title_room = (full - lead - trailing_width - tokens.sizes.text_to_control).max(0.0);
        let row = Row {
            title: self.title,
            full,
            lead,
            leading_width,
            title_width,
            title_room,
            trailing_width,
            trailing_gap: trailing_gap(
                trailing_width,
                self.trailing_inset,
                tokens.sizes.text_to_control,
            ),
        };

        let least_room = title_room - strip_to_come(ui.ctx());
        if trailing_width > 0.0 && least_room < title_width.min(MIN_TEXT_WIDTH) {
            row::stacked(ui, &row, leading, trailing);
            run(self.toolbar, ui);
        } else {
            row::beside(
                ui,
                &row,
                RowActions {
                    leading,
                    toolbar: self.toolbar,
                    trailing,
                },
            );
        }
    }
}

fn control<'a>(width: f32, actions: impl FnOnce(&mut Ui) + 'a) -> Control<'a> {
    (width, Box::new(actions))
}

/// A control's width and actions, or no width and nothing to draw.
fn split(control: Option<Control<'_>>) -> (f32, Option<Actions<'_>>) {
    control.map_or((0.0, None), |(width, actions)| (width, Some(actions)))
}

fn run(actions: Option<Actions<'_>>, ui: &mut Ui) {
    if let Some(actions) = actions {
        actions(ui);
    }
}

/// Tells screen readers that `label` is a heading of `level`, so Orca's
/// heading keys find page, section and dialog titles.
pub(super) fn mark_heading(ui: &Ui, label: &egui::Response, text: &str, level: usize) {
    ui.ctx().accesskit_node_builder(label.id, |node| {
        node.set_role(egui::accesskit::Role::Heading);
        node.set_level(level);
        node.set_label(text);
    });
}

/// A page's title on the toolbar row with `trailing` (tabs, refresh) at its
/// right. See [`PageHeader`].
pub fn page_header<'a>(
    ui: &mut Ui,
    title: &'a str,
    subtitle: &'a str,
    trailing_width: f32,
    trailing: impl FnOnce(&mut Ui) + 'a,
) {
    PageHeader::new(title, subtitle)
        .trailing(trailing_width, trailing)
        .show(ui);
}

fn title_heading(column: &mut Ui, title: &str) {
    let tokens = tokens::current(column.ctx());
    let shown = column.add(
        Label::new(rich(
            column,
            title,
            Weight::Regular,
            PAGE_TITLE,
            tokens.text,
        ))
        .truncate(),
    );

    mark_heading(column, &shown, title, 1);
}

fn one_line_width(ui: &Ui, title: &str) -> f32 {
    let tokens = tokens::current(ui.ctx());
    egui::WidgetText::from(rich(ui, title, Weight::Regular, PAGE_TITLE, tokens.text))
        .into_galley(
            ui,
            Some(egui::TextWrapMode::Extend),
            f32::INFINITY,
            egui::TextStyle::Body,
        )
        .size()
        .x
}

pub fn section_heading(ui: &mut Ui, title: &str, detail: &str) {
    SectionHeading::new(title).detail(detail).show(ui);
}

/// A heading in the `SECTION` size for a page without a [`PageHeader`]: its
/// title at `level` 1 and its sections at 2.
pub fn large_heading(ui: &mut Ui, title: &str, level: usize) {
    let tokens = tokens::current(ui.ctx());
    let shown = ui.label(rich(ui, title, Weight::Bold, SECTION, tokens.text));
    mark_heading(ui, &shown, title, level);
}

/// The heading of a part inside a section, such as a package's
/// dependencies, with a short `detail` such as their count.
pub fn minor_heading(ui: &mut Ui, title: &str, detail: Option<&str>) {
    let tokens = tokens::current(ui.ctx());
    ui.scope(|ui| {
        // As tall as its text, so it starts on one line with text beside
        // it rather than lower in a control's height.
        ui.spacing_mut().interact_size.y = 0.0;
        ui.horizontal(|ui| {
            let shown = ui.label(rich(ui, title, Weight::SemiBold, BODY, tokens.text));
            mark_heading(ui, &shown, title, 3);

            if let Some(detail) = detail {
                ui.label(rich(ui, detail, Weight::Plain, SMALL, tokens.secondary));
            }
        });
    });
}

/// A section's heading with a sentence on what it holds right under it,
/// then the room before the section's card.
pub fn section_intro(ui: &mut Ui, title: &str, intro: &str) {
    SectionHeading::new(title).show(ui);
    let tokens = tokens::current(ui.ctx());
    ui.add(Label::new(rich(ui, intro, Weight::Plain, BODY, tokens.secondary)).wrap());
    ui.add_space(tokens.sizes.heading_gap);
}
