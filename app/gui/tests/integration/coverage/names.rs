//! A screen reader tells the controls of a page apart by their names, so
//! rows whose buttons share a text name their row too.

use std::collections::BTreeMap;

use egui::Theme;
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use toolbox_gui::{App, Setup};
use toolbox_services::page::PageId;

use super::{WIDE, page, pages};

fn shared(harness: &Harness<'static, App>) -> Vec<(Role, String)> {
    let mut seen = BTreeMap::<_, u8>::new();
    for role in [Role::Button, Role::Switch, Role::CheckBox] {
        for node in harness.query_all_by_role(role) {
            let name = node.accesskit_node().label().unwrap_or_default();
            *seen.entry((role, name)).or_default() += 1;
        }
    }

    seen.into_iter()
        .filter_map(|(control, count)| (count > 1).then_some(control))
        .collect()
}

#[test]
fn no_two_controls_of_a_page_share_a_name() {
    let mut found = Vec::new();
    for id in pages() {
        let harness = page(id, Theme::Dark, WIDE, Setup::default());
        found.extend(shared(&harness).into_iter().map(|control| (id, control)));
    }

    // The rows of these pages come from the services of their own tests.
    for (id, controls) in [
        (PageId::Configs, shared(crate::configs::configs().harness())),
        (PageId::Network, shared(crate::network::network().harness())),
        (PageId::Users, shared(crate::users::users().harness())),
    ] {
        found.extend(controls.into_iter().map(|control| (id, control)));
    }

    assert!(found.is_empty(), "{found:#?}");
}
