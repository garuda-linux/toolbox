//! What a list keeps of its rows between frames: one struct per row id,
//! holding the sizes and marks the row's widgets left under its id. The
//! list drops the struct of a row once the row left its items.

use core::hash::{Hash as _, Hasher as _};
use std::hash::DefaultHasher;

use egui::{Context, Id, IdSet, Ui};

use super::{ListItem, Rows, row_id};

/// One size a row keeps for the next frame, as a field of [`RowMemory`].
pub type Size = fn(&mut RowMemory) -> &mut Option<f32>;

/// What one row keeps between frames.
#[derive(Clone, Copy, Debug, Default)]
pub struct RowMemory {
    /// Its height when last laid out, the divider above included.
    pub height: Option<f32>,
    /// How tall the content of a fixed height row was, to centre it.
    pub content: Option<f32>,
    /// Whether the row's hover fill is on, so a Soft button on it reads
    /// as on a raised surface.
    pub raised: Option<bool>,
    /// When a key last changed what lies inside the row, so its switch
    /// jumps instead of sliding.
    pub keyboard: Option<f64>,
    /// The width and height of the row's actions and its words.
    pub actions_width: Option<f32>,
    pub actions_height: Option<f32>,
    pub words: Option<f32>,
    /// The width of the controls at the end of the row's line.
    pub trailing: Option<f32>,
    /// The text and controls of a split row, see `split_row`.
    pub split: Option<[f32; 4]>,
}

/// The rows of one list that keep memory, and the item set they were
/// kept for.
#[derive(Clone, Debug, Default)]
struct Kept {
    items: u64,
    rows: IdSet,
}

/// A row and the list it belongs to.
#[derive(Clone, Copy, Debug)]
pub struct RowOf {
    pub list: Id,
    pub row: Id,
}

pub fn get(ui: &Ui, row: Id) -> RowMemory {
    ui.data(|data| data.get_temp::<RowMemory>(memory_id(row)))
        .unwrap_or_default()
}

/// Changes what `row` keeps, from any ui or context.
pub fn write(ctx: &Context, row: Id, change: impl FnOnce(&mut RowMemory)) {
    ctx.data_mut(|data| change(data.get_temp_mut_or_default::<RowMemory>(memory_id(row))));
}

/// [`write`] for a row of `list`, which the list then sweeps with the rest of
/// its rows.
pub fn update(ui: &Ui, RowOf { list, row }: RowOf, change: impl FnOnce(&mut RowMemory)) {
    write(ui.ctx(), row, change);
    ui.data_mut(|data| {
        data.get_temp_mut_or_default::<Kept>(kept_id(list))
            .rows
            .insert(row);
    });
}

/// Drops what the rows that left `items` kept, once the item set
/// changed. The set is told by its length and its first and last keys,
/// so a frame reads two rows, not all of them.
pub(super) fn sweep<R>(ui: &Ui, list: Id, items: &R)
where
    R: Rows + ?Sized,
{
    let now = fingerprint(items);
    let kept = ui.data_mut(|data| {
        let kept = data.get_temp_mut_or_default::<Kept>(kept_id(list));
        if kept.items == now {
            return None;
        }

        kept.items = now;
        Some(core::mem::take(&mut kept.rows))
    });

    let Some(rows) = kept.filter(|rows| !rows.is_empty()) else {
        return;
    };

    let live: IdSet = (0..items.len())
        .filter_map(|index| items.get(index).map(|item| row_id(list, item.key())))
        .collect();

    let (stay, gone): (IdSet, IdSet) = rows.into_iter().partition(|row| live.contains(row));
    ui.data_mut(|data| {
        #[expect(
            clippy::iter_over_hash_type,
            reason = "each row forgets its own memory alone"
        )]
        for row in &gone {
            data.remove::<RowMemory>(memory_id(*row));
        }

        data.get_temp_mut_or_default::<Kept>(kept_id(list))
            .rows
            .extend(stay);
    });
}

fn fingerprint<R>(items: &R) -> u64
where
    R: Rows + ?Sized,
{
    let len = items.len();
    let mut hasher = DefaultHasher::new();
    len.hash(&mut hasher);
    for index in [Some(0), len.checked_sub(1)] {
        let item = index.and_then(|index| items.get(index));
        item.as_ref().map(ListItem::key).hash(&mut hasher);
    }

    hasher.finish()
}

fn memory_id(row: Id) -> Id {
    row.with("toolbox_gui_kit::row_memory")
}

fn kept_id(list: Id) -> Id {
    list.with("toolbox_gui_kit::rows_kept")
}
