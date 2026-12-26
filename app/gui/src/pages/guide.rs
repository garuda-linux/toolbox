//! The User guide page: the pages of `docs/src`, built into the app.
//!
//! Three panes: the guide's pages at the left, the open one in the
//! middle, its headings at the right while the window is wide enough. A
//! narrow window shows the open page alone, and its pages on request. A
//! search over every page takes the middle while it holds text.

#[cfg(test)]
mod tests;

mod article;
mod contents;
mod ends;
mod markdown;
mod outline;
mod panes;
mod picture;
mod results;

use egui::{Rect, ScrollArea, Ui, UiBuilder, pos2};
use toolbox_gui_kit::theme::show_scroll;
use toolbox_gui_kit::toasts;
use toolbox_gui_kit::widgets::{BodyShape, ButtonKind, PillButton, page_toolbar};
use toolbox_guide::{Guide, Hit, Link};

use self::panes::Panes;
use self::picture::Enlarged;
use super::header::{search, title_header};
use super::{PageContext, PageView};
use crate::command::AppCommand;
use crate::i18n::Arg;
use crate::{i18n, links};

/// The widest the three panes get together.
const WIDTH: f32 = 1240.0;
/// Kept free at the right of a pane, so its scroll bar never covers text.
const SCROLL_ROOM: f32 = 12.0;

#[derive(Debug)]
pub struct GuidePage {
    /// The open page's file under `docs/src`.
    file: String,
    /// The heading to bring into view, until it is drawn.
    target: Option<String>,
    /// The open page changed, so it starts at its top.
    fresh: bool,
    search: String,
    /// The last search and its hits, kept while the search stays.
    found: (String, Vec<Hit<'static>>),
    /// A page asked for that the guide lacks, until the toast says so.
    missing: Option<String>,
    /// The picture shown large.
    lightbox: Option<Enlarged>,
    /// Whether the page is too narrow for the list beside the open page.
    narrow: bool,
    list: List,
}

/// Whether the list takes the place of the open page, in a narrow page only.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum List {
    Closed,
    /// Asked for, so its next frame scrolls to the open page.
    Opening,
    Open,
}

impl Default for GuidePage {
    fn default() -> Self {
        Self {
            file: toolbox_guide::FIRST_PAGE.to_owned(),
            target: None,
            fresh: true,
            search: String::new(),
            found: (String::new(), Vec::new()),
            missing: None,
            lightbox: None,
            narrow: false,
            list: List::Closed,
        }
    }
}

impl GuidePage {
    /// Opens the guide page `file`, at `anchor` when given. A file the
    /// guide lacks opens the first page, and a toast says so.
    pub fn show(&mut self, file: &str, anchor: Option<&str>) {
        let known = toolbox_guide::embedded().page(file).is_some();
        file.clone_into(&mut self.file);
        if !known {
            tracing::warn!("the guide has no page {file}");
            self.missing = Some(file.to_owned());
            toolbox_guide::FIRST_PAGE.clone_into(&mut self.file);
        }

        self.target = anchor.filter(|_| known).map(str::to_owned);
        self.fresh = true;
        self.list = List::Closed;
        self.search.clear();
    }

    fn lists(&self) -> bool {
        self.list != List::Closed
    }

    /// The button of a narrow page that swaps the open page and the list.
    fn swap(&mut self, ui: &mut Ui) {
        if !self.narrow {
            return;
        }

        let ctx = ui.ctx().clone();
        let open = self.lists();
        let (text, name) = if open {
            ("guide-back", "guide-back-name")
        } else {
            ("guide-contents", "guide-contents")
        };

        let text = i18n::text(&ctx, text);
        let name = i18n::text(&ctx, name);
        if PillButton::new(&text, ButtonKind::Soft)
            .named(&name)
            .show(ui)
            .clicked()
        {
            self.list = if open { List::Closed } else { List::Opening };
            self.search.clear();
        }
    }

    /// Escape returns from the list like Back does.
    fn escape_back(&self, ui: &Ui) -> bool {
        self.lists() && crate::shell::take_escape(ui)
    }

    /// The header of this frame is drawn by then, so the frame a window
    /// becomes narrow or wide in is drawn again.
    fn fold(&mut self, ui: &Ui, narrow: bool) {
        if self.narrow != narrow {
            self.narrow = narrow;

            ui.ctx()
                .request_discard("the guide's list folded or unfolded");
        }

        if !narrow || !self.search.trim().is_empty() || self.escape_back(ui) {
            self.list = List::Closed;
        }
    }

    fn article(
        &mut self,
        ui: &mut Ui,
        panes: &Panes,
        guide: &Guide,
        context: &PageContext<'_>,
    ) -> Option<Link> {
        let shown = article::show(ui, panes.middle, guide, self, context);

        // Every heading of the page is drawn each frame, so a target
        // not reached in one is not on the page.
        self.target = None;

        if shown.enlarged.is_some() {
            self.lightbox = shown.enlarged;

            ui.ctx().request_repaint();
        }

        let picked = panes
            .outline
            .zip(guide.page(&self.file))
            .and_then(|(right, page)| {
                let current = shown.current.as_deref();
                pane(ui, right, "guide-outline", |headings| {
                    outline::show(headings, page, current)
                })
            });

        shown.jump.or(picked)
    }

    fn results(&mut self, ui: &mut Ui, middle: Rect) -> Option<Link> {
        let query = self.search.trim();
        if self.found.0 != query {
            self.found = (query.to_owned(), toolbox_guide::embedded().search(query));
        }

        let hits = &self.found.1;
        pane(ui, middle, ("guide-results", query), |places| {
            results::show(places, hits, query)
        })
    }

    fn follow(&mut self, ctx: &egui::Context, jump: Link) {
        match jump {
            Link::Page { file, anchor } => self.show(&file, anchor.as_deref()),
            Link::Anchor(anchor) => self.target = Some(anchor),
            Link::Web(address) => links::open(ctx, &address),
        }
    }
}

impl PageView for GuidePage {
    fn header(&mut self, ui: &mut Ui, _context: &PageContext<'_>) -> bool {
        title_header(ui, "page-guide", "page-guide-subtitle");
        page_toolbar(
            ui,
            self,
            |page, ui| _ = search(ui, &mut page.search, "guide-search", "guide-search"),
            Self::swap,
        );
        true
    }

    fn ui(&mut self, ui: &mut Ui, context: &PageContext<'_>) {
        let _ui = tracing::trace_span!("guide ui").entered();
        let guide = toolbox_guide::embedded();
        if let Some(file) = self.missing.take() {
            let page = [("page", Arg::from(&file))];
            context.commands.send(AppCommand::Toast {
                kind: toasts::Kind::Error,
                text: i18n::text_with(ui.ctx(), "guide-page-missing", &page).into_owned(),
            });
        }

        // Shown before the article, so the click that asked for it is not
        // also taken as a click on the large picture or beside it.
        let open = self
            .lightbox
            .as_ref()
            .is_some_and(|picture| picture::lightbox(ui.ctx(), picture));

        if !open {
            self.lightbox = None;
        }

        let full = below_purpose(ui);
        let panes = Panes::new(full);
        self.fold(ui, panes.narrow());

        let contents = if self.lists() {
            Some(full)
        } else {
            panes.contents
        };

        let mut jump = contents.and_then(|left| {
            let reveal = self.fresh || self.list == List::Opening;
            pane(ui, left, "guide-contents", |list| {
                contents::show(list, guide, &self.file, reveal)
            })
        });

        if self.lists() {
            self.list = List::Open;
        } else {
            let picked = if self.search.trim().is_empty() {
                self.article(ui, &panes, guide, context)
            } else {
                self.results(ui, panes.middle)
            };

            jump = jump.or(picked);
        }

        if let Some(jump) = jump {
            self.follow(ui.ctx(), jump);
        }

        ui.advance_cursor_after_rect(full);
    }

    fn shape(&self) -> BodyShape {
        BodyShape::Panes { width: WIDTH }
    }
}

fn pane<R>(
    ui: &mut Ui,
    rect: Rect,
    salt: impl core::hash::Hash + core::fmt::Debug,
    body: impl FnOnce(&mut Ui) -> R,
) -> R {
    let mut inner = ui.new_child(UiBuilder::new().max_rect(rect));
    show_scroll(
        &mut inner,
        ScrollArea::vertical().id_salt(salt).auto_shrink(false),
        |scrolled| {
            scrolled.set_width(scrolled.available_width() - SCROLL_ROOM);
            body(scrolled)
        },
    )
    .inner
}

/// The body below the purpose, which the body draws first, so the panes
/// do not overlap its line.
fn below_purpose(ui: &Ui) -> Rect {
    Rect::from_min_max(
        pos2(ui.max_rect().left(), ui.cursor().top()),
        ui.max_rect().max,
    )
}
