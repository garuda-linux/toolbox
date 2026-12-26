//! The command palette (Ctrl+K). Without text it lists every page and
//! command, with text also Maintenance's tasks, apps and packages, the
//! group with the best row first. The typing keeps the focus, Up and Down
//! move the marked row, Enter takes it.

mod found;
mod row;
#[cfg(test)]
mod tests;

use std::rc::Rc;

use egui::scroll_area::ScrollBarVisibility;
use egui::{Context, EventFilter, Id, Key, Modifiers, Response, ScrollArea};
use toolbox_gui_kit::theme::show_scroll;
use toolbox_gui_kit::widgets::{
    DialogWidth, Modal, SearchTexts, empty_state, loading_label, menu_heading, search_field,
};
use toolbox_gui_kit::{UiExt as _, icons};

use self::found::{Asked, Pick, Row, Section};
use crate::artwork::Artwork;
use crate::command::{Command, CommandSender};
use crate::i18n;
use crate::pages::PageContext;

/// Whether the palette is open and what was typed. Not persisted.
#[derive(Debug, Default)]
pub struct Palette {
    open: bool,
    query: String,
    /// The row Enter takes, back to the first as the text changes.
    marked: usize,
    /// The rows of the last frame, while their inputs hold.
    found: Option<(Asked, Rc<[Row]>)>,
    /// The sections that show every row, until the text changes.
    expanded: Vec<Section>,
    /// The list starts at its top again, on opening and on new text.
    to_top: bool,
}

/// What a frame of the list came to.
#[derive(Debug, Default)]
struct Listed {
    /// The clicked row's command and whether the click came from the keyboard.
    chosen: Option<(Pick, bool)>,
    /// The row the pointer moved onto.
    pointed: Option<usize>,
    /// The marked row's widget.
    marked: Option<Id>,
}

impl Palette {
    /// An open palette keeps what is typed, as the sidebar's search asks
    /// once more for a letter typed before the palette has the focus.
    pub fn open(&mut self) {
        if self.open {
            return;
        }

        self.open = true;
        self.query.clear();
        self.marked = 0;
        self.expanded.clear();
        self.to_top = true;
    }

    pub const fn is_open(&self) -> bool {
        self.open
    }

    pub fn close(&mut self) {
        self.open = false;

        // A closed palette need not keep the snapshot its rows were found in.
        self.found = None;
    }

    /// Whether the palette is open with no dialog over it.
    pub fn holds_keyboard(&self, ctx: &Context) -> bool {
        let top = ctx.memory(egui::Memory::top_modal_layer);
        self.open && top.is_some_and(|layer| layer.id == palette_id())
    }

    /// A command chosen from the keyboard goes out as
    /// [`Command::Keyed`], so what it opens shows at once.
    pub fn show(&mut self, ctx: &Context, context: &PageContext<'_>, commands: &CommandSender) {
        if !self.open {
            return;
        }

        self.take_passed_query(ctx);
        let rows = found::cached(&mut self.found, ctx, context, &self.query, &self.expanded);

        let title = i18n::text(ctx, "command-open-palette");

        // From the top, so the field stays put as the list changes length.
        let modal = Modal::new(palette_id(), &title)
            .instant()
            .top_anchored()
            .width(DialogWidth::Small)
            .show(ctx, |ui| {
                let width = ui.available_width();

                // Taken before the field sees them, which would move its
                // cursor with them.
                let moved = self.move_mark(ui, rows.len());
                let search = self.field(ui, &title);

                let entered = ui
                    .input(|input| input.key_pressed(Key::Enter))
                    .then(|| rows.get(self.marked))
                    .flatten()
                    .map(|row| (row.pick.clone(), true));

                // The bar keeps its room beside the rows, shown or not, so the
                // dialog is as wide with a short list as with a long one.
                let rows_width = width - ui.spacing().scroll.allocated_width();
                if rows.is_empty() {
                    nothing_found(ui, found::reading(context));
                    return entered;
                }

                let area = self.list_area(ui);
                let shown = show_scroll(ui, area, |ui| {
                    self.list(ui, context, &rows, moved, rows_width)
                });

                let Listed {
                    chosen: clicked,
                    pointed,
                    marked,
                } = shown.inner;

                // A screen reader follows the mark while the field keeps the
                // focus. On opening it reads the field first.
                if let Some(row) = marked.filter(|_| self.marked > 0 || !self.query.is_empty()) {
                    ui.ctx().accesskit_node_builder(search.id, |node| {
                        node.set_active_descendant(row.accesskit_id());
                    });
                }

                if let Some(index) = pointed {
                    self.marked = index;
                }

                entered.or(clicked)
            });

        if modal.closed {
            self.close();
        }

        match modal.inner {
            Some((Pick::Run(command), by_key)) => {
                send(commands, command, by_key);
                self.close();
            }
            Some((Pick::Expand(section), _)) => self.expanded.push(section),
            None => {}
        }
    }

    /// The search field, which keeps the focus.
    fn field(&mut self, ui: &mut egui::Ui, title: &str) -> Response {
        let width = ui.available_width();
        let texts = SearchTexts {
            name: title,
            hint: &i18n::text(ui, "palette-search"),
            clear: &i18n::text(ui, "search-clear"),
        };

        let search = search_field(ui, texts.name, &mut self.query, texts, width);
        if search.changed() {
            self.marked = 0;
            self.expanded.clear();
            self.to_top = true;
        }

        ui.add_space(ui.tokens().sizes.control_gap);

        // toolbox-lint: allow(raw-focus) The field keeps the focus as long as the palette is open, and shows its cursor.
        search.request_focus();

        // Up and Down move the mark, so the focus stays out of the
        // rows. Escape is left out, as it closes the palette.
        let filter = EventFilter {
            horizontal_arrows: true,
            vertical_arrows: true,
            ..EventFilter::default()
        };

        ui.memory_mut(|memory| memory.set_focus_lock_filter(search.id, filter));

        search
    }

    /// Text typed into the sidebar's search goes on as this palette's query.
    fn take_passed_query(&mut self, ctx: &Context) {
        if let Some(text) = ctx.data_mut(|data| data.remove_temp::<String>(seed_id())) {
            self.query.push_str(&text);
            self.marked = 0;
            self.expanded.clear();
        }
    }

    fn list_area(&mut self, ui: &egui::Ui) -> ScrollArea {
        let area = ScrollArea::vertical()
            .scroll_bar_visibility(ScrollBarVisibility::AlwaysVisible)
            .max_height(ui.tokens().sizes.palette_list_height);

        if core::mem::take(&mut self.to_top) {
            area.vertical_scroll_offset(0.0)
        } else {
            area
        }
    }

    /// The rows under their group labels, the marked one shown as selected
    /// and scrolled to after a key `moved` it.
    ///
    /// Only a moving pointer takes the mark, so a list scrolled by the
    /// keys under a resting one keeps the key's mark.
    fn list(
        &self,
        ui: &mut egui::Ui,
        context: &PageContext<'_>,
        rows: &[Row],
        moved: bool,
        width: f32,
    ) -> Listed {
        let pictures = context.service::<Artwork>().pictures();
        let pointer_moved = ui.input(|input| {
            input
                .events
                .iter()
                .any(|event| matches!(event, egui::Event::PointerMoved(_)))
        });

        let mut listed = Listed::default();
        let mut section = None;
        for (index, row) in rows.iter().enumerate() {
            if section != Some(row.section) {
                section = Some(row.section);
                menu_heading(ui, &row.section.label(ui.ctx()));
            }

            let marked = index == self.marked;
            let response = row::show(ui, pictures, row, marked, width);
            if marked {
                listed.marked = Some(response.id);
                if moved {
                    response.scroll_to_me(None);
                }
            }

            if pointer_moved && response.hovered() {
                listed.pointed = Some(index);
            }

            if response.clicked() {
                let by_key = !response.clicked_by(egui::PointerButton::Primary);
                listed.chosen = Some((row.pick.clone(), by_key));
            }
        }

        listed
    }

    /// Moves the mark by the Up and Down pressed this frame, wrapping at
    /// the ends. Returns whether it moved.
    fn move_mark(&mut self, ui: &egui::Ui, count: usize) -> bool {
        let (up, down) = ui.input_mut(|input| {
            (
                input.count_and_consume_key(Modifiers::NONE, Key::ArrowUp),
                input.count_and_consume_key(Modifiers::NONE, Key::ArrowDown),
            )
        });

        if count == 0 || up == down {
            return false;
        }

        let marked = self.marked.min(count - 1);
        let steps = (down + count - up % count) % count;
        self.marked = (marked + steps) % count;
        true
    }
}

/// Says that no entry fits, or that a list is still being read.
fn nothing_found(ui: &mut egui::Ui, reading: bool) {
    let ctx = ui.ctx().clone();
    if reading {
        loading_label(ui, &i18n::text(&ctx, "packages-loading"));
        return;
    }

    let title = i18n::text(&ctx, "palette-no-match");
    let detail = i18n::text(&ctx, "palette-no-match-detail");
    _ = empty_state(ui, icons::SYSTEM_SEARCH, &title, &detail);
}

/// Sends what the palette chose. From the keyboard a page or shell
/// command goes as [`Command::Keyed`], as its shortcut would.
fn send(commands: &CommandSender, command: Command, by_key: bool) {
    commands.send(match command {
        Command::Ui(command) if by_key => Command::Keyed(command),
        other @ (Command::Ui(_) | Command::App(_) | Command::Confirmed(_) | Command::Keyed(_)) => {
            other
        }
    });
}

/// Passes `text` on as the query of the palette that opens next, so the
/// sidebar's typing is not lost. It waits until the palette is open, after
/// the text that waits already.
pub(super) fn pass_query(ctx: &Context, text: &str) {
    ctx.data_mut(|data| {
        data.get_temp_mut_or_default::<String>(seed_id())
            .push_str(text);
    });
}

fn seed_id() -> Id {
    Id::unique("toolbox_gui::palette::query")
}

fn palette_id() -> Id {
    Id::unique("toolbox_gui::palette")
}
