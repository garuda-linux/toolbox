//! After `egui_term`, the caller owns the [`Terminal`] and the widget only draws it.

mod input;
mod keys;
mod paint;
mod pointer;
mod scroll;
#[cfg(test)]
mod tests;

use egui::accesskit::{Live, Role};
use egui::{Color32, Pos2, Rect, Response, Sense, TextStyle, Ui, Vec2, WidgetInfo, pos2, vec2};
use toolbox_terminal::{CellPoint, Screen, Terminal, TerminalSize};

use self::keys::owner_id;
pub use self::keys::owns_keys;
use self::paint::{Look, paint};
use crate::palette::{self, Palette};
use crate::tokens;

#[derive(Debug)]
pub struct TerminalView<'a> {
    terminal: &'a mut Terminal,
    /// The accessible name, as Orca announces the Console.
    label: &'a str,
    /// How to leave, which the locked keys hide. Read with the name.
    hint: Option<&'a str>,
    /// The grid's colour, the terminal's fill unless set.
    ground: Option<Color32>,
    /// Whether a program runs in it. Without one the cursor hides and the
    /// keys stay the app's, as nothing reads what is typed.
    running: bool,
    /// Nothing was printed, so without a program there is nothing to
    /// select either.
    empty: bool,
}

#[derive(Debug)]
pub struct Output {
    pub response: Response,
    pub bytes: Vec<u8>,
    /// The size that fills the widget. The caller clamps it and resizes
    /// the terminal and the program together.
    pub fitting: TerminalSize,
}

struct Grid {
    rect: Rect,
    /// One cell, in points.
    cell: Vec2,
    columns: usize,
    rows: usize,
    /// The scrollback line of the top row, for [`CellPoint`]s.
    first_line: usize,
}

impl<'a> TerminalView<'a> {
    #[must_use = "the view does nothing until shown"]
    pub const fn new(terminal: &'a mut Terminal, label: &'a str) -> Self {
        Self {
            terminal,
            label,
            hint: None,
            ground: None,
            running: true,
            empty: false,
        }
    }

    /// Tells a screen reader how to leave the terminal.
    #[must_use = "the view does nothing until shown"]
    pub const fn hint(mut self, hint: &'a str) -> Self {
        self.hint = Some(hint);
        self
    }

    /// Lays the grid on `ground`. A see-through one is left to the frame
    /// around the view, which fills it once for grid and margin alike.
    #[must_use = "the view does nothing until shown"]
    pub const fn ground(mut self, ground: Color32) -> Self {
        self.ground = Some(ground);
        self
    }

    /// Whether a program runs in the terminal, true unless set. While none
    /// does, the cursor hides and the keys are the app's, but for the copy
    /// of a selection and the keys that scroll the output.
    #[must_use = "the view does nothing until shown"]
    pub const fn running(mut self, running: bool) -> Self {
        self.running = running;
        self
    }

    /// Whether nothing was printed yet, false unless set. An empty terminal
    /// without a program takes neither the focus nor a drag.
    #[must_use = "the view does nothing until shown"]
    pub const fn empty(mut self, empty: bool) -> Self {
        self.empty = empty;
        self
    }

    pub fn show(mut self, ui: &mut Ui) -> Output {
        let _ui = tracing::trace_span!("terminal view").entered();
        let font = TextStyle::Monospace.resolve(ui.style());
        let cell =
            ui.fonts_mut(|fonts| vec2(fonts.glyph_width(&font, 'M'), fonts.row_height(&font)));

        let idle = self.empty && !self.running;
        let sense = if idle {
            Sense::hover()
        } else {
            Sense::click_and_drag()
        };

        let (events, held) = ui.input(|input| (input.events.clone(), input.modifiers));
        let leaves = self.leave(ui, &events, held);
        let (rect, response) = ui.allocate_exact_size(ui.available_size(), sense);
        let label = self.label;
        response.widget_info(|| WidgetInfo::labeled(Role::Terminal, true, label));

        let grid = Grid::of(rect, cell, self.terminal);
        if idle {
            response.surrender_focus();
        } else if (response.clicked() && !response.double_clicked()) || response.drag_started() {
            // The second click of a double click on Apply lands in the
            // terminal Apply just opened. One that began here gave the
            // focus with its first click.
            response.request_focus();
        } else {
            // The focus stays where it is.
        }

        let owner = self.running.then_some(response.id);
        ui.ctx()
            .data_mut(|data| data.insert_temp(owner_id(), owner));

        let focused = leaves || response.has_focus();
        let mut bytes = self.keys(ui, response.id, &events, held, focused);
        bytes.extend(pointer::handle(
            ui,
            &response,
            &grid,
            self.terminal,
            &events,
            held,
        ));

        // The terminal sits on the darkest surface, set off from the sheet.
        // Its fitted colours mix from that solid fill even over a glass
        // ground, or black and white would turn see-through too.
        let tokens = tokens::current(ui.ctx());
        let terminal = tokens.terminal;
        let palette = Palette {
            view: terminal,
            ..palette::current(ui.ctx())
        };

        let look = Look {
            palette: &palette,
            ansi: &tokens.terminal_ansi,
            font: &font,
            ground: self.ground.unwrap_or(terminal),
            running: self.running,
        };

        let selection = self.terminal.selection();
        let view = self.terminal.view();
        paint(&ui.painter_at(rect), &grid, &view, &look, selection);
        self.speak(ui, &response, &view);

        Output {
            response,
            bytes,
            fitting: grid.fitting(),
        }
    }

    /// The text on screen as the node's value. It is a polite live region
    /// only while the last line asks something, such as a password or a
    /// Y/n prompt, so progress output does not flood the screen reader.
    ///
    /// The text is built only while a screen reader asks for the tree.
    fn speak(&self, ui: &Ui, response: &Response, view: &Screen) {
        ui.ctx().accesskit_node_builder(response.id, |node| {
            let text = screen_text(view);
            let asks = asks(&text);
            node.set_value(text);
            node.set_live(if asks { Live::Polite } else { Live::Off });
            if let Some(hint) = self.hint {
                node.set_description(hint);
            }
        });
    }
}

impl Grid {
    fn of(rect: Rect, cell: Vec2, terminal: &Terminal) -> Self {
        let size = terminal.size();

        Self {
            rect,
            cell,
            columns: usize::from(size.columns),
            rows: usize::from(size.rows),
            first_line: terminal
                .history_len()
                .saturating_sub(terminal.display_offset()),
        }
    }

    fn cells(&self, row: usize, column: usize, count: usize) -> Rect {
        let min = pos2(
            self.cell.x.mul_add(float(column), self.rect.left()),
            self.cell.y.mul_add(float(row), self.rect.top()),
        );

        Rect::from_min_size(min, vec2(self.cell.x * float(count), self.cell.y))
    }

    fn screen_cell(&self, pos: Pos2) -> (usize, usize) {
        let column = whole_cells((pos.x - self.rect.left()) / self.cell.x);
        let row = whole_cells((pos.y - self.rect.top()) / self.cell.y);

        (
            row.min(self.rows.saturating_sub(1)),
            column.min(self.columns.saturating_sub(1)),
        )
    }

    /// The cell under `pos`, counted over scrollback and screen.
    fn cell_point(&self, pos: Pos2) -> CellPoint {
        let (row, column) = self.screen_cell(pos);

        CellPoint {
            line: self.first_line.saturating_add(row),
            column,
        }
    }

    /// The most cells that fit, at least two columns and one row.
    fn fitting(&self) -> TerminalSize {
        let columns = whole_cells(self.rect.width() / self.cell.x).max(2);
        let rows = whole_cells(self.rect.height() / self.cell.y).max(1);

        TerminalSize {
            columns: u16::try_from(columns).unwrap_or(u16::MAX),
            rows: u16::try_from(rows).unwrap_or(u16::MAX),
        }
    }
}

#[expect(
    clippy::as_conversions,
    clippy::cast_precision_loss,
    reason = "cell counts are far below where f32 loses whole numbers"
)]
const fn float(count: usize) -> f32 {
    count as f32
}

#[expect(
    clippy::as_conversions,
    clippy::cast_precision_loss,
    reason = "wheel line counts are small"
)]
const fn float_i32(count: i32) -> f32 {
    count as f32
}

/// Whole cells in `cells`, 0 for anything below one or not a number.
#[expect(
    clippy::as_conversions,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "floored, non-negative and checked first, no From exists for f32"
)]
const fn whole_cells(cells: f32) -> usize {
    if cells.is_finite() && cells >= 1.0 {
        cells.floor() as usize
    } else {
        0
    }
}

/// Whole wheel lines in `lines`, towards zero.
#[expect(
    clippy::as_conversions,
    clippy::cast_possible_truncation,
    reason = "clamped to a small range first, no From exists for f32"
)]
const fn whole_lines(lines: f32) -> i32 {
    if lines.is_finite() {
        lines.trunc().clamp(-1000.0, 1000.0) as i32
    } else {
        0
    }
}

/// Whether the last line of `text` waits for an answer: it ends in a
/// colon, a question mark or a closing bracket of choices.
fn asks(text: &str) -> bool {
    text.lines()
        .last()
        .is_some_and(|line| line.trim_end().ends_with([':', '?', ']']))
}

/// The rows of `view` as lines, each without its trailing blanks, and no
/// blank lines after the last written one.
fn screen_text(view: &Screen) -> String {
    let mut text = String::new();
    view.write_text(&mut text);
    text.truncate(text.trim_end().len());
    text
}
