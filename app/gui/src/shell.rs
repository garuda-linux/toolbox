mod changes;
mod console_panel;
mod escape;
mod focus_back;
mod palette;
mod sidebar;
mod status_bar;

pub use changes::{
    BuildNote, ChangesState, Clear, Hold, HoldReason, focus_apply_on_open as focus_changes_apply,
    popover_shows as changes_shown,
};
pub use console_panel::end_words;
pub use console_panel::focus::{
    closed_by_key as console_closed_by_key, on_open as focus_console_on_open,
    opened_by_key as console_opened_by_key,
};
#[cfg(any(test, feature = "testing"))]
pub use console_panel::layer as console_layer;
use egui::{CentralPanel, Color32, Context, Frame, Id, Panel, Rect, Ui, UiBuilder};
pub use escape::take as take_escape;
pub use palette::Palette;
use toolbox_core::ChangeView;
use toolbox_core::features::console::run::RunName;
use toolbox_gui_kit::fonts::BODY;
use toolbox_gui_kit::toasts::{self, Toasts};
use toolbox_gui_kit::widgets::{
    PageParts, cover_page_bottom, page_layout_shaped, push_height, start_page_entry,
};
use toolbox_gui_kit::{Loadable, UiExt as _, frost, theme, tokens};
use toolbox_plan::PackageName;
use toolbox_plan::protocol::Mode;

use crate::command::CommandSender;
use crate::console::Console;
use crate::i18n;
use crate::page::PageId;
use crate::pages::{PageContext, Pages};
use crate::snapshot::Reading;

/// A pane's title size, the sidebar's and the Changes popover's alike.
const PANE_TITLE: f32 = BODY;

/// What the shell draws from. The app owns it, the shell only reads it,
/// except for state that belongs to the window alone: dragging the
/// sidebar shut, the palette's text, an open question, and the Console's
/// terminal (its scroll position and size).
pub struct View<'app> {
    pub page: PageId,
    pub pages: &'app mut Pages,
    pub context: &'app PageContext<'app>,
    pub mode: Mode,
    pub sidebar_expanded: &'app mut bool,
    pub console_open: bool,
    pub snap: Snap,
    pub console: &'app mut Console,
    pub palette: &'app mut Palette,
    pub changes: &'app [ChangeView],
    pub changes_ui: &'app mut ChangesState,
    pub reading: &'app Reading,
    /// Quit was confirmed during a run, the window closes once it stopped.
    pub stopping: bool,
    /// Why Apply waits: a restored queue the pages' guards have not checked
    /// yet, or the build orders of queued AUR packages.
    pub held: Option<&'app Hold>,
    /// The notes of the queued AUR builds, by package name.
    pub build_notes: &'app [(PackageName, BuildNote)],
    pub toasts: &'app mut Toasts,
}

/// What a shortcut changed this frame, so it jumps there rather than
/// slides: motion follows the pointer, never the keyboard.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Snap {
    pub sidebar: bool,
    pub console: bool,
    /// A shortcut opened another page, so it shows in place at once.
    pub page: bool,
}

#[expect(
    clippy::too_many_lines,
    reason = "the shell draws its parts in one order, and each part is a line or two of the view"
)]
pub fn show(ui: &mut Ui, view: View<'_>, commands: &CommandSender) {
    let View {
        page,
        pages,
        context,
        mode,
        sidebar_expanded,
        console_open,
        snap,
        console,
        palette,
        changes,
        changes_ui,
        reading,
        stopping,
        held,
        build_notes,
        toasts,
    } = view;

    escape::begin(ui.ctx());
    console_panel::focus::note_opener(ui.ctx(), console_open);
    let status = status_bar::show(ui, reading, mode);
    let side_reading = status_bar::reads_apart(reading, mode);
    sidebar::show(
        ui,
        sidebar::Now {
            current: page,
            reading: side_reading,
            instant: snap.sidebar,
        },
        sidebar_expanded,
        commands,
    );

    let changes = shown_changes(pages, page, changes_ui.open, changes);
    let queued = changes::Queued {
        changes,
        held,
        notes: build_notes,
        running: console.running(),
        applying: console.running() && *console.run_name() == RunName::Queue,
        console_open,
    };

    let sheet = console_sheet(console_open, snap, mode);

    // The sheet lies over the page, so the page keeps its size. While it
    // shows, the queue sits in its header and the band gives the page
    // its room back.
    let out = console_panel::out(ui.ctx(), sheet);
    let band = (out <= 0.0 && !changes.is_empty()).then(|| changes_band(ui));
    let page_rect = page_area(ui, page, snap.page, pages, context);

    let at = console_panel::At {
        sheet,
        place: console_panel::Place {
            room: page_rect,
            out,
        },
        editing: crate::pages::editing(context),
        locked: database_locked(context),
    };

    let queue_least = changes::inline_least(ui, queued);
    let draw_queue = |header: &mut Ui| changes::inline(header, queued, changes_ui, commands);
    let sheet_shown = console_panel::show(ui.ctx(), at, console, commands, queue_least, draw_queue);

    if sheet_shown.is_none() {
        let room = band.unwrap_or(page_rect);
        changes::footer(ui.ctx(), room, queued, changes_ui, commands);
    }

    changes::give_back(ui.ctx(), page_rect, changes_ui);
    console_panel::focus::give_back(ui.ctx(), page_rect, console_open);

    status.inspect(|rect| status_bar::fill(ui, *rect, reading, mode, commands));
    let ctx = ui.ctx().clone();

    // Notes stand above the Console's sheet and the list of queued changes,
    // not over the last line of one or the buttons of the other.
    let notes_room = [sheet_shown, changes::popover_rect(&ctx)]
        .into_iter()
        .flatten()
        .fold(page_rect, |room, over| {
            room.with_max_y(room.bottom().min(over.top()))
        });

    notices(&ctx, notes_room, stopping, toasts);
    palette.show(&ctx, context, commands);
}

/// A page with its own way to apply shows the queue as empty.
fn shown_changes<'list>(
    pages: &mut Pages,
    page: PageId,
    open: bool,
    changes: &'list [ChangeView],
) -> &'list [ChangeView] {
    if pages.view(page).queue_shown().shows(open) {
        changes
    } else {
        &[]
    }
}

/// The fill of a bar over the page. Over the live blur it is the frost's
/// tint. With the glass on it lays no tint over the translucent window,
/// unless no live blur runs under the bar: then the glass layer veils the
/// page, so its words never show bare under the bar's.
fn bar_fill(ctx: &Context) -> Color32 {
    let tokens = tokens::current(ctx);
    if theme::translucent(ctx) {
        if frost::live(ctx) {
            tokens.band
        } else {
            tokens.window_glass
        }
    } else if frost::live(ctx) {
        tokens.frost
    } else {
        tokens.pane
    }
}

const fn console_sheet(open: bool, snap: Snap, mode: Mode) -> console_panel::Sheet {
    console_panel::Sheet {
        open,
        instant: snap.console,
        mode,
    }
}

fn database_locked(context: &PageContext<'_>) -> bool {
    let facts = context.home.facts.and_then(Loadable::get);
    facts.is_some_and(|facts| facts.database_locked == Ok(true))
}

fn changes_band(ui: &mut Ui) -> Rect {
    let tokens = tokens::current(ui.ctx());
    Panel::bottom("changes_band")
        .exact_size(tokens.sizes.changes_chrome + push_height(ui))
        .resizable(false)
        .show_separator_line(false)
        .frame(Frame::new().fill(tokens.band))
        .show(ui, |_ui| {})
        .response
        .rect
}

/// The page in the room the bars left, `jump` when a shortcut opened it.
fn page_area(
    ui: &mut Ui,
    page: PageId,
    jump: bool,
    pages: &mut Pages,
    context: &PageContext<'_>,
) -> Rect {
    open_page(ui.ctx(), page, jump);
    let band = tokens::current(ui.ctx()).band;

    // Its own id, as the Changes band before it comes and goes with the
    // queue and would shift every id on the page, and so drop its focus.
    let scope = UiBuilder::new().scope_id(Id::unique("toolbox_gui::shell::page"));
    ui.scope_builder(scope, |ui| {
        CentralPanel::default()
            .frame(Frame::new().fill(band))
            .show(ui, |ui| {
                // The page paints on under the Console, so the sheet's frost
                // shows it blurred. Its scroll area ends at the sheet's top.
                if let Some(cover) = console_panel::cover(ui.ctx()) {
                    cover_page_bottom(ui.ctx(), ui.max_rect().bottom() - cover.top());
                }

                ui.name_pane(&i18n::text(ui.ctx(), "pane-page"));
                let parts = PageParts {
                    header: |shown: &mut Pages, area: &mut Ui| {
                        shown.view(page).header(area, context)
                    },
                    body: |shown: &mut Pages, area: &mut Ui| shown.view(page).ui(area, context),
                    footer: |shown: &mut Pages, area: &mut Ui| {
                        shown.view(page).footer(area, context)
                    },
                };

                let place = pages.view(page).place();
                let shape = pages.view(page).shape();
                page_layout_shaped(ui, (page, place), pages, parts, shape);
            })
            .response
            .rect
    })
    .inner
}

fn notices(ctx: &Context, page: Rect, stopping: bool, toasts: &mut Toasts) {
    let texts = toasts::Texts {
        name: &i18n::text(ctx, "toast-name"),
    };

    if stopping {
        status_bar::note(ctx, page, &i18n::text(ctx, "close-stopping-title"));
    }

    toasts.show(ctx, page, texts);
}

/// Another page the pointer opened fades in. A shortcut's page and another
/// tab of the same page show in place.
fn open_page(ctx: &Context, page: PageId, jump: bool) {
    let shown = Id::unique("toolbox_gui::shell::shown_page");
    let before = ctx.data_mut(|data| {
        let before = data.get_temp::<PageId>(shown);
        data.insert_temp(shown, page);
        before
    });

    if before.is_some_and(|before| before != page) && !jump {
        start_page_entry(ctx);
    }
}
