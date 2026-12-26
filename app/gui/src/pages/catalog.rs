//! The pages that show one toggle catalog and nothing else: Components, and
//! Gaming with its launchers, tools and emulators.

#[cfg(test)]
mod tests;

use egui::Ui;
use tracing::Span;

use super::toggles::TogglePage;
use super::{PageContext, PageView};
use crate::catalogs::CatalogId;

#[derive(Debug)]
pub struct CatalogPages {
    pub components: CatalogPage,
    pub gaming: CatalogPage,
}

#[derive(Debug)]
pub struct CatalogPage {
    pub(super) page: TogglePage,
    /// `tracing` names a span at compile time, so each page brings its own.
    span: fn() -> Span,
}

impl Default for CatalogPages {
    fn default() -> Self {
        Self {
            components: CatalogPage {
                page: TogglePage::new(
                    CatalogId::Components,
                    "page-components",
                    "page-components-subtitle",
                )
                .waiting_for_plans(),
                span: || tracing::trace_span!("components ui"),
            },
            gaming: CatalogPage {
                page: TogglePage::new(CatalogId::Gaming, "page-gaming", "page-gaming-subtitle")
                    .waiting_for_plans(),
                span: || tracing::trace_span!("gaming ui"),
            },
        }
    }
}

impl PageView for CatalogPage {
    fn header(&mut self, ui: &mut Ui, context: &PageContext<'_>) -> bool {
        self.page.header(ui, context);
        true
    }

    fn ui(&mut self, ui: &mut Ui, context: &PageContext<'_>) {
        let _ui = (self.span)().entered();
        self.page.ui(ui, context, None);
    }
}
