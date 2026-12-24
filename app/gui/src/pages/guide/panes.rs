use egui::{Rect, pos2};

const CONTENTS_WIDTH: f32 = 232.0;
const OUTLINE_WIDTH: f32 = 208.0;
const PANE_GAP: f32 = 32.0;
/// The narrowest the open page gets before "On this page" leaves.
const READER_MIN: f32 = 560.0;
/// The narrowest it gets before the list of pages leaves too.
const ALONE_BELOW: f32 = 240.0;

/// Where each part of the page goes, `None` for one that lacks the room.
#[derive(Clone, Copy, Debug)]
pub(super) struct Panes {
    pub contents: Option<Rect>,
    pub middle: Rect,
    pub outline: Option<Rect>,
}

impl Panes {
    pub(super) fn new(full: Rect) -> Self {
        let beside_list = full.width() - CONTENTS_WIDTH - PANE_GAP;
        if beside_list < ALONE_BELOW {
            return Self {
                contents: None,
                middle: full,
                outline: None,
            };
        }

        let outlined = beside_list - OUTLINE_WIDTH - PANE_GAP >= READER_MIN;
        let outline = outlined
            .then(|| Rect::from_min_max(pos2(full.right() - OUTLINE_WIDTH, full.top()), full.max));

        let contents = full.with_max_x(full.left() + CONTENTS_WIDTH);
        let right = outline.map_or_else(|| full.right(), |outline| outline.left() - PANE_GAP);

        Self {
            contents: Some(contents),
            middle: Rect::from_x_y_ranges(contents.right() + PANE_GAP..=right, full.y_range()),
            outline,
        }
    }

    pub(super) const fn narrow(&self) -> bool {
        self.contents.is_none()
    }
}
