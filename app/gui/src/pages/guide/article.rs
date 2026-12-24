use egui::{Rect, ScrollArea, Ui, UiBuilder};
use toolbox_gui_kit::theme::show_scroll;
use toolbox_gui_kit::widgets::scroll_by_page_keys;
use toolbox_gui_kit::{UiExt as _, toasts};
use toolbox_guide::{Guide, Link};

use super::markdown::{self, Reader};
use super::picture::Enlarged;
use super::{GuidePage, ends};
use crate::command::AppCommand;
use crate::i18n;
use crate::pages::PageContext;

/// The widest the text of a page runs, so lines stay readable.
const TEXT_WIDTH: f32 = 760.0;

#[derive(Debug, Default)]
pub(super) struct Shown {
    pub jump: Option<Link>,
    pub current: Option<String>,
    pub enlarged: Option<Enlarged>,
}

pub(super) fn show(
    ui: &mut Ui,
    rect: Rect,
    guide: &Guide,
    state: &mut GuidePage,
    context: &PageContext<'_>,
) -> Shown {
    let Some(page) = guide.page(&state.file) else {
        return Shown::default();
    };

    let mut area = ScrollArea::vertical()
        .id_salt(("guide-article", &state.file))
        .auto_shrink(false);

    if state.fresh {
        area = area.vertical_scroll_offset(0.0);
        state.fresh = false;

        // The first pass of a page does not know yet whether its scroll bar
        // takes room, so it is drawn again before anyone sees it.
        ui.ctx().request_discard("a newly shown guide page");
    }

    let mut reader = Reader::new(state.target.as_deref());
    let mut inner = ui.new_child(
        // Blocks are named by their place alone, and egui keeps a sideways
        // scroll place per name.
        UiBuilder::new()
            .id_salt(("guide-page", &state.file))
            .max_rect(rect),
    );

    let view_top = rect.top();
    let scrolled = show_scroll(&mut inner, area, |column| {
        column.set_width(column.available_width());
        column.set_max_width(TEXT_WIDTH.min(column.available_width()));
        ends::top_line(column, page, context);
        markdown::blocks(column, &page.blocks, &mut reader);
        ends::neighbours(column, guide, page, &mut reader.jump);
        column.add_space(column.tokens().sizes.section_gap);
        scroll_by_page_keys(column, rect);
    });

    if reader.copied {
        context.commands.send(AppCommand::Toast {
            kind: toasts::Kind::Info,
            text: i18n::text(ui.ctx(), "guide-code-copied").into_owned(),
        });
    }

    // The last headings of a page may never reach the top of the view, so
    // the end of the page marks the last one.
    let view = scrolled.inner_rect.height();
    let page_height = scrolled.content_size.y;
    let at_end =
        page_height > view && scrolled.state.clamped_offset().y + view >= page_height - 1.0;

    let current = if at_end {
        reader.headings.last()
    } else {
        reader
            .headings
            .iter()
            .take_while(|(_, top)| *top <= view_top + 24.0)
            .last()
            .or_else(|| reader.headings.first())
    }
    .map(|(anchor, _)| anchor.clone());

    Shown {
        jump: reader.jump,
        current,
        enlarged: reader.enlarged,
    }
}
