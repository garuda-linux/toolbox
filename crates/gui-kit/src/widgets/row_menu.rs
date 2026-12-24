//! A row's menu, after Rerun's context menus: the ⋮ button at the row's
//! right, and the same items on a right click anywhere on the row or the
//! Menu key on the focused row.

use egui::{Align, Layout, Popup, PopupAnchor, PopupKind, Pos2, Response, Ui};

use super::menu::{hand_back, hide_while_unsettled, menu_for, menu_glass, menu_items, menu_width};
use super::{RowState, icon_button};
use crate::icons;

/// The ⋮ button, named `name`, shows `items` in its menu and on a right
/// click of the row. It goes before the row's button, as on every page.
///
/// The Menu key or Shift+F10 on the focused row opens it and moves the
/// focus to the button, so Down enters the menu. In a disabled `ui`
/// neither opens.
pub fn row_menu(
    ui: &mut Ui,
    row: &RowState,
    name: &str,
    mut items: impl FnMut(&mut Ui),
) -> Response {
    let button = icon_button(ui, icons::OVERFLOW_MENU, name);
    let enabled = ui.is_enabled();
    let open = enabled && row.menu;
    if open {
        button.request_focus();
    }

    menu_for(ui, &button, open, &mut items);
    if enabled {
        context_menu(ui, (row, &button), name, &mut items);
    }

    button
}

/// It closes onto `button`, as the row takes the focus only while it is its
/// list's Tab stop.
fn context_menu(
    ui: &Ui,
    (row, button): (&RowState, &Response),
    name: &str,
    items: &mut dyn FnMut(&mut Ui),
) {
    let ctx = ui.ctx();
    let id = row.response.id.with("context-menu");
    let at_id = id.with("at");
    let opened_at = if row.response.secondary_clicked() {
        ctx.pointer_interact_pos()
    } else {
        None
    };

    if let Some(at) = opened_at {
        ctx.data_mut(|data| data.insert_temp(at_id, at));
        Popup::open_id(ctx, id);
    }

    let Some(at) = ctx.data(|data| data.get_temp::<Pos2>(at_id)) else {
        return;
    };

    if !Popup::is_id_open(ctx, id) {
        return;
    }

    let glass = menu_glass(ui);
    let shown = Popup::new(
        id,
        ctx.clone(),
        PopupAnchor::Position(at),
        row.response.layer_id,
    )
    .kind(PopupKind::Menu)
    .layout(Layout::top_down(Align::Min))
    .open_memory(None)
    .anchor_widget(row.response.id)
    .accessible_name(name)
    .width(menu_width(ui, id))
    .frame(glass.frame())
    .show(|popup| menu_items(glass, popup, id, items));

    if let Some(shown) = shown {
        hide_while_unsettled(ctx, id, shown.response.layer_id);
        hand_back(ui, &shown.response, shown.inner, button);
    }
}
