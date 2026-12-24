use egui_kittest::kittest::{NodeT as _, Queryable as _};
use toolbox_core::features::configs::viewing::Viewing;

use super::{listed, page, reviewing};

#[test]
fn only_the_file_under_review_can_be_edited_again() {
    let mut harness = page(listed().with(reviewing(), Viewing::default()));
    harness.get_by_label("Cancel").click();
    harness.run();

    let offered: Vec<bool> = harness
        .query_all_by_label_contains("Edit, ")
        .map(|button| !button.accesskit_node().is_disabled())
        .collect();

    assert_eq!(offered.iter().filter(|enabled| **enabled).count(), 1);
    assert!(offered.len() > 1, "{offered:?}");
}

#[test]
fn a_frame_with_the_same_inputs_builds_no_config_rows() {
    let mut harness = page(listed());
    let built = harness.state().page.rows.builds();

    harness.step();
    harness.step();
    assert_eq!(harness.state().page.rows.builds(), built);

    harness.get_by_label_contains("Show the Files, ").click();
    harness.run();
    assert_eq!(harness.state().page.rows.builds(), built + 1);
    assert!(super::shows(&harness, "audio.conf"));

    "grub".clone_into(&mut harness.state_mut().page.search);
    harness.run();
    assert_eq!(harness.state().page.rows.builds(), built + 2);
}

#[test]
fn the_files_of_an_opened_folder_are_indented_under_it() {
    let mut harness = page(listed());
    harness.get_by_label_contains("Show the Files, ").click();
    harness.run();

    // The row's own node starts at the card's edge, its title further in.
    let left = |label: &str| {
        harness
            .query_all_by_label(label)
            .map(|node| node.rect().left())
            .fold(f32::MIN, f32::max)
    };

    let (folder, file) = (left("modprobe.d"), left("audio.conf"));
    assert!(
        file > folder + 8.0,
        "audio.conf at {file}, its folder at {folder}"
    );
}

#[test]
fn a_frame_with_the_same_comparison_measures_no_review_rows() {
    let mut harness = page(listed().with(reviewing(), Viewing::default()));
    let measured = harness.state().page.measured.builds();
    assert_eq!(measured, 1);

    harness.step();
    harness.step();
    assert_eq!(harness.state().page.measured.builds(), measured);
}
