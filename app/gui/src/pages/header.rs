#[cfg(test)]
mod tests;

use egui::{Response, Ui};
use toolbox_gui_kit::UiExt as _;
use toolbox_gui_kit::widgets::{
    ICON_PADDING, PILL_INSET, PageHeader, SEARCH_LEAST, SearchTexts, icon_button_width,
    page_header, refresh_button_busy, search_field, segmented_width, segmented_within,
};

use crate::i18n;
use crate::pages::Titled;

/// A tab of a page, named by its text id.
pub(super) trait TabText: Copy + PartialEq {
    fn text_id(self) -> &'static str;
}

#[derive(Clone, Copy, Debug)]
pub(super) struct TabbedIds<'a> {
    pub title: &'a str,
    pub subtitle: &'a str,
    /// What screen readers call the row of tabs.
    pub tabs: &'a str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tabbed<T> {
    pub picked: Option<T>,
    pub refresh: bool,
}

pub(super) fn title_header(ui: &mut Ui, title: &str, subtitle: &str) {
    let ctx = ui.ctx().clone();
    page_header(
        ui,
        &i18n::text(&ctx, title),
        &i18n::text(&ctx, subtitle),
        0.0,
        |_| {},
    );
}

/// Returns whether Read again was clicked or F5 pressed. While `reading`,
/// neither starts a second read. The `toolbar` is the page's search and
/// sort, see [`PageHeader::toolbar`].
pub(super) fn refresh_header_reading(
    ui: &mut Ui,
    Titled {
        title,
        detail: subtitle,
    }: Titled<'_>,
    reading: bool,
    toolbar: impl FnOnce(&mut Ui),
) -> bool {
    let ctx = ui.ctx().clone();
    let mut pressed = false;
    let (title, subtitle) = (i18n::text(&ctx, title), i18n::text(&ctx, subtitle));
    PageHeader::new(&title, &subtitle)
        .trailing(icon_button_width(), |slot| {
            pressed = read_again(slot, reading);
        })
        .trailing_inset(ICON_PADDING)
        .toolbar(toolbar)
        .show(ui);

    pressed
}

/// The tabs of a page and its Read again, which spins while `reading`.
pub(super) fn tabbed_header_reading<T>(
    ui: &mut Ui,
    ids: TabbedIds<'_>,
    tabs: &[T],
    current: T,
    reading: bool,
    toolbar: impl FnOnce(&mut Ui),
) -> Tabbed<T>
where
    T: TabText,
{
    let ctx = ui.ctx().clone();
    let title = i18n::text(&ctx, ids.title);
    let subtitle = i18n::text(&ctx, ids.subtitle);
    let names: Vec<_> = tabs
        .iter()
        .map(|tab| (*tab, i18n::text(&ctx, tab.text_id())))
        .collect();

    let options: Vec<(T, &str)> = names.iter().map(|(tab, name)| (*tab, &**name)).collect();
    let width = tabs_and_refresh_width(ui, &options);
    let mut done = Tabbed {
        picked: None,
        refresh: false,
    };

    PageHeader::new(&title, &subtitle)
        .trailing(width, |slot| {
            // Read again touches the tabs, see `tabs_and_refresh_width`.
            slot.spacing_mut().item_spacing.x = 0.0;
            let name = i18n::text(&ctx, ids.tabs);
            let room = slot.available_width() - icon_button_width();
            done.picked = segmented_within(slot, ids.tabs, &name, room, &options, current).value;
            done.refresh = read_again(slot, reading);
        })
        .trailing_inset(PILL_INSET)
        .toolbar(toolbar)
        .show(ui);

    done
}

/// A page's search field. It sits at its wanted width, or less when its
/// toolbar row leaves less room, and a sort drawn after it on the row stands
/// one group gap away.
pub fn search(ui: &mut Ui, text: &mut String, name: &str, hint: &str) -> Response {
    let ctx = ui.ctx().clone();
    let (name, hint, clear) = (
        i18n::text(&ctx, name),
        i18n::text(&ctx, hint),
        i18n::text(&ctx, "search-clear"),
    );

    let texts = SearchTexts {
        name: &name,
        hint: &hint,
        clear: &clear,
    };

    let wanted = ui.tokens().sizes.search_width;
    let width = field_width(ui.available_width(), wanted);
    search_field(ui, texts.name, text, texts, width)
}

/// `wanted`, or less when the `room` left of the row holds no more, never
/// less than [`SEARCH_LEAST`] so the field keeps its hint and clear button.
const fn field_width(room: f32, wanted: f32) -> f32 {
    wanted.min(room).max(SEARCH_LEAST)
}

/// Read again touches the tabs. The pill's and the glyph's insets
/// alone part what both paint by more than a group gap, so any closer would
/// overlap their rects.
fn tabs_and_refresh_width<T>(ui: &Ui, options: &[(T, &str)]) -> f32 {
    segmented_width(ui, options) + icon_button_width()
}

pub(super) fn read_again(ui: &mut Ui, reading: bool) -> bool {
    let name = i18n::text(ui.ctx(), "common-read-again");
    let busy = reading.then(|| i18n::text(ui.ctx(), "common-reading"));

    refresh_button_busy(ui, &name, busy.as_deref())
        .value
        .is_some()
}
