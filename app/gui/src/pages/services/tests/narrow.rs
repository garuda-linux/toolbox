//! A tiling desktop may make the window narrower than the app asks for.

use egui::accesskit::Role;
use egui::vec2;
use egui_kittest::kittest::Queryable as _;
use toolbox_core::features::services::Shown;
use toolbox_gui_kit::testing::{painted_text, sideways_handles};
use toolbox_plan::{Toggle, UnitScope};
use toolbox_state::services::FileState;

use super::super::ServicesPage;
use super::boot::wished;
use super::{loaded, unit};
use crate::command::ServiceCommand;
use crate::testing::assert_rows_keep_clear_of_their_lines;

#[test]
fn rows_keep_clear_of_the_lines_between_them_at_every_width() {
    let units = ["avahi-daemon.service", "sshd.service", "cups.service"]
        .map(|name| unit(name, "Does one thing", FileState::Static))
        .to_vec();

    let mut harness = loaded(units).harness(ServicesPage::default());
    harness.state_mut().page.filter.shown = Shown::All;

    // The switches go below the text somewhere in between.
    for width in 380_u16..=440 {
        harness.set_size(vec2(f32::from(width), 900.0));
        harness.run();
        assert_rows_keep_clear_of_their_lines(&harness);
    }
}

#[test]
fn the_tooltip_of_an_endless_description_leaves_most_of_the_window_free() {
    let endless = "A description that never ends. ".repeat(100);
    let units = vec![unit("a.service", endless.trim(), FileState::Static)];
    let mut harness = loaded(units).harness(ServicesPage::default());
    harness.state_mut().page.filter.shown = Shown::All;
    harness.set_size(vec2(480.0, 800.0));
    harness.run();
    harness
        .get_by_role_and_label(Role::Label, endless.trim())
        .hover();
    harness.run_steps(60);

    let heights: Vec<f32> = harness
        .query_all_by_role_and_label(Role::Label, endless.trim())
        .map(|label| label.rect().height())
        .collect();

    assert_eq!(heights.len(), 2, "the row and one tooltip");
    assert!(heights.iter().all(|height| *height < 400.0), "{heights:?}");
}

#[test]
fn a_long_name_gives_way_to_what_waits_for_apply() {
    let long = format!("{}.service", "a-very-long-name-".repeat(9));
    let unit = unit(&long, "Does one thing", FileState::Disabled);
    let mut fixture = loaded(vec![unit.clone()]);
    fixture.changes = wished(
        &mut fixture,
        ServiceCommand::Enable {
            scope: UnitScope::System,
            unit: unit.name,
            on: Toggle::On,
        },
    )
    .expect("the change is queued");

    let mut harness = fixture.harness(ServicesPage::default());
    harness.state_mut().page.filter.shown = Shown::All;

    for (language, words) in [
        ("en-US", "Queued: enable"),
        ("de-DE", "Vorgemerkt: aktivieren"),
    ] {
        crate::i18n::set_language(&harness.ctx, &language.parse().unwrap());
        for width in (380_u16..=1000).step_by(20).map(f32::from) {
            harness.set_size(vec2(width, 800.0));
            harness.run();
            assert_eq!(sideways_handles(&harness), [], "{width} px");

            let queued = painted_text(&harness, words).expect("it is painted");
            assert!(
                !queued.galley.elided,
                "{width} px: the queued change is cut"
            );
        }
    }
}

/// The tag repeats what the switch says, so it goes first.
#[test]
fn the_file_state_gives_way_before_the_name_does() {
    let units = vec![unit(
        "systemd-timesyncd.service",
        "Syncs time",
        FileState::Static,
    )];

    let mut harness = loaded(units).harness(ServicesPage::default());
    harness.state_mut().page.filter.shown = Shown::All;
    harness.set_size(vec2(440.0, 800.0));
    harness.run();

    let name = painted_text(&harness, "systemd-timesyncd.service").expect("it is painted");
    assert!(!name.galley.elided);
}
