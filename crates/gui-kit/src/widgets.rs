//! The app's own controls, painted by hand as spotifast's are.
//!
//! Each takes a rect from `allocate_exact_size`, its accessible name and
//! role, the shapes from the tokens, and one focus look. Pages build from
//! these and never pick colours or sizes themselves.

mod action_row;
mod banner;
pub(crate) mod buttons;
mod card;
mod check;
mod check_row;
mod chip;
mod choice;
pub mod columns;
mod corner_button;
mod dim;
mod empty;
mod field;
mod filter_chips;
mod focus;
mod form;
mod heading;
mod held;
mod highlight;
mod icon_tile;
mod layout;
mod letter_tile;
mod link_row;
pub(crate) mod list;
mod loading;
mod mark_word;
mod menu;
mod meter;
mod modal;
mod nav;
mod number;
mod page;
mod page_keys;
mod painted_row;
mod press;
mod property;
pub(crate) mod removable;
mod roving;
mod row_menu;
mod search;
mod secret;
mod secret_field;
mod segmented;
mod select;
mod sides;
mod skeleton;
mod spin;
mod status_tile;
mod surface;
mod switch;
#[cfg(test)]
mod tests;
mod text;
mod text_box;
mod text_link;
mod text_rows;
mod tile;
mod top_light;

pub use action_row::{ActionRow, actions_stacked};
pub use banner::{banner, no_banner};
pub use buttons::{
    ButtonKind, ICON_PADDING, break_before_pill, icon_button, icon_button_width, named_pill_button,
    pill_button, pill_button_at_least, pill_button_with_icon, pill_button_with_icon_at_least,
    pill_width, pill_width_with_icon, push_height, refresh_button_busy, right_buttons,
    run_now_button, sidebar_button,
};
pub use card::{Place, card, card_row, padded_card};
pub use check_row::{CHECK_ROW_HEIGHT, CheckRowTexts, check_row, check_row_with_line};
pub use chip::{
    Chip, Tone, chip, counted_chips, named_chips, queued_tag, status_dot, status_dot_on_row,
    status_dot_then, status_dot_width, tag, tag_in_line, tag_on_row, tag_width, toggle_chips,
};
pub use choice::Choice;
pub use corner_button::corner_button;
pub use dim::{dim_picture, dimmed};
pub use empty::{empty_state, empty_state_action};
pub use field::{forget_text, text_field, value_field};
pub use filter_chips::{Filter, filter_chips};
pub(crate) use focus::install as install_focus;
pub use focus::{
    edge_ring, focus_as_keyboard, focus_from_keyboard, keyboard_focus, pass_focus,
    selected_focus_ring, terminal_focus_line,
};
pub use form::{field_note, form_note, form_row, under_form_control};
use heading::mark_heading;
pub use heading::{
    PageHeader, SEARCH_LEAST, SectionHeading, large_heading, minor_heading, page_header,
    page_toolbar, section_heading, section_intro, toolbar_end_inset,
};
pub use held::wait_for_release;
pub use highlight::{highlighted, matches};
pub use icon_tile::{ICON_EDGE, paint_icon, paint_marked_icon};
pub use layout::{
    MIN_TEXT_WIDTH, Wrap, split_row, split_row_in, title_beside, title_capitals_top, title_line,
    trailing,
};
pub use letter_tile::{hue_of, initial, paint_letter_tile};
pub use link_row::link_row_at_least;
#[cfg(any(test, feature = "testing"))]
pub use list::forget_rows;
pub use list::{
    ListItem, RowHeights, RowList, RowState, Rows, row_height, split_row_height, text_block_height,
    text_block_height_with,
};
pub use loading::{loading_indicator, loading_label};
pub(crate) use menu::install as install_menus;
pub use menu::{menu_action, menu_button, menu_heading, menu_item, sidebar_menu_button};
pub use meter::meter;
pub use modal::{
    Asked, Confirmation, DialogWidth, Modal, ModalOutcome, Pending, Question, above_answers,
    confirm_buttons, confirm_buttons_iconed, confirm_buttons_when, confirm_buttons_why, question,
    run_now_buttons,
};
use nav::mark_selected;
pub use nav::{
    EdgeFade, HIGHLIGHT_TOP, ICON as NAV_ICON, NAV_INSET, NavDensity, NavGroup, NavLook, NavWidth,
    SIDE_INSET, group_label, group_label_height, highlight_rect, nav_divider, nav_divider_height,
    nav_row,
};
pub use number::{NumberCommit, NumberField, NumberResponse};
pub use page::{BodyShape, PageParts, cover_page_bottom, page_layout_shaped, start_page_entry};
pub use page_keys::{scroll_by_page_keys, show_paged, show_paged_rows};
pub use press::first_click;
pub use property::{PropertyList, PropertyTexts, property_list, property_text_rise};
pub use removable::{lock_mark, locked_tag, removable_tag};
pub use row_menu::row_menu;
pub use search::{SearchTexts, request_search_focus, search_field, search_field_unrequested};
pub use secret::SecretText;
pub use secret_field::{SecretTexts, secret_field, secret_field_before};
pub use segmented::{PILL_INSET, segmented, segmented_width, segmented_within};
pub use select::Select;
pub use sides::{Side, SidePick, Sides};
pub use skeleton::{SkeletonRows, after_skeleton, hold_content, skeleton_list, skeleton_rows};
pub use spin::{SpinTexts, spin_field};
pub use status_tile::{live_status_dot, paint_status_tile, status_tile, status_word};
pub use surface::{ClickSurface, SurfaceLook};
pub use switch::switch;
pub use text::{line, mono_small, rich};
pub use text_box::{text_box, text_box_at};
pub use text_link::{counted_disclosure, disclosure, text_button, text_link, wrapped_text_link};
pub use text_rows::{TextRow, TextRows};
pub use tile::link_tile;
pub(crate) use top_light::paint_top_light;
