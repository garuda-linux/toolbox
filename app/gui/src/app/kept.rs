//! What the next start opens with.

use eframe::CreationContext;

use super::App;
use crate::page::PageId;
use crate::window_state::WindowState;

impl App {
    pub(super) fn keep_state(&mut self) {
        let state = WindowState {
            sidebar_expanded: self.fold.chosen(self.state.sidebar_expanded),
            ..self.state.clone()
        };

        if self.kept.as_ref() == Some(&state) {
            return;
        }

        if let Some(store) = &self.prefs.setup.store {
            store.keep_state(state.clone());
        }

        self.kept = Some(state);
    }
}

/// The state of the last run, on the page a start option names. Without
/// `state.json` it is the one eframe's `app.ron` kept before.
pub(super) fn restored(
    cc: &CreationContext<'_>,
    kept: Option<WindowState>,
    open: Option<PageId>,
) -> WindowState {
    let old = || eframe::get_value(cc.storage?, eframe::APP_KEY);
    let mut state = kept.or_else(old).unwrap_or_default();

    if let Some(page) = open {
        state.page = page;
    }

    state
}
