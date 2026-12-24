//! The search, the sort and the tabs of the header at every width.

use egui::accesskit::Role;
use egui_kittest::kittest::Queryable as _;
use toolbox_core::features::users::Refusal;
use toolbox_gui_kit::widgets::SEARCH_LEAST;

use super::{page, sent, unlocked};
use crate::command::{AppCommand, Command};
use crate::page::PageId;
use crate::refused::Refused;
use crate::testing::rect_of;

#[test]
fn another_tab_drops_the_refusal() {
    let mut users = unlocked();
    users.set_refusal(Some(Refused {
        refusal: Refusal::LastAdmin,
        subject: "grace".to_owned(),
    }));

    let mut harness = page(users);
    harness
        .get_by_role_and_label(Role::RadioButton, "Groups")
        .click();
    harness.run();

    assert_eq!(
        sent(&harness),
        [Command::from(AppCommand::DismissRefusal(PageId::Users))]
    );
}

#[test]
fn the_search_keeps_its_least_width_at_every_page_width() {
    for (language, search) in [("en-US", "Search users"), ("de-DE", "Benutzer suchen")] {
        let mut narrow = Vec::new();
        for width in (500_u16..1100).step_by(20) {
            let width = f32::from(width);
            let mut harness = page(unlocked());
            crate::i18n::set_language(&harness.ctx, &language.parse().unwrap());
            harness.set_size(egui::vec2(width, 700.0));
            harness.run();

            let field = rect_of(&harness, Role::TextInput, search);
            if field.width() < SEARCH_LEAST - 0.5 {
                narrow.push((width, field.width()));
            }
        }

        assert!(narrow.is_empty(), "{language}: {narrow:?}");
    }
}
