//! Without an absolute `HOME` or `XDG_STATE_HOME` the queue has no file.
//! The window keeps it in memory and says so once, at start.

use egui::{Context, Id, Label};
use toolbox_gui_kit::fonts::{BODY, Weight};
use toolbox_gui_kit::tokens;
use toolbox_gui_kit::widgets::{ModalWrapper, Pending, rich};

use crate::i18n;

fn pending() -> Pending<()> {
    Pending::new(Id::unique("toolbox_gui::app::homeless"))
}

/// Opens the dialog with the first frame.
pub(super) fn raise(ctx: &Context) {
    pending().hold(ctx, ());
}

/// The dialog until Close, Escape or a click beside it.
pub(super) fn show(ctx: &Context) {
    let pending = pending();
    if pending.get(ctx).is_none() {
        return;
    }

    let title = i18n::text(ctx, "changes-unsaved-title");
    let close = i18n::text(ctx, "dialog-close");
    let secondary = tokens::current(ctx).secondary;
    let modal = ModalWrapper::new(pending.dialog(), &title)
        .title_bar(&close)
        .show(ctx, |ui| {
            let body = i18n::text(ctx, "changes-unsaved-body");
            ui.add(Label::new(rich(ui, &body, Weight::Regular, BODY, secondary)).wrap());
        });

    if modal.closed {
        pending.release(ctx);
    }
}
