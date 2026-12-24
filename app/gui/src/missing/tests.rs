use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;

use super::{REINSTALL, WINDOW, options, show};

// Not `INSTALLED_DIR`, which a Nix build points into the store.
const FOLDER: &str = "/usr/share/garuda-toolbox/catalog";

fn harness() -> Harness<'static> {
    Harness::builder()
        .with_size(egui::Vec2::from(WINDOW))
        .build_ui(|ui| {
            toolbox_gui_kit::install(ui.ctx());
            egui::CentralPanel::default().show(ui, |ui| {
                show(ui, std::path::Path::new(FOLDER));
            });
        })
}

#[test]
fn the_state_names_the_missing_folder_and_offers_quit() {
    let mut harness = harness();
    harness.run();

    assert!(harness.query_by_label_contains(FOLDER).is_some());
    assert!(
        harness
            .query_by_role_and_label(Role::Button, "Quit")
            .is_some()
    );

    harness.snapshot("missing/catalog_dark");
}

#[test]
fn the_folder_and_the_reinstall_command_can_be_copied() {
    let mut harness = harness();
    harness.run();

    assert!(harness.query_by_label_contains(REINSTALL).is_some());
    for name in ["Copy Missing folder", "Copy Reinstall with"] {
        assert!(
            harness
                .query_by_role_and_label(Role::Button, name)
                .is_some(),
            "no {name} button"
        );
    }
}

#[test]
fn the_state_stands_in_the_middle_of_the_window() {
    let mut harness = harness();
    harness.run();

    let title = harness
        .get_by_label("Garuda Toolbox Is Not Installed Completely")
        .rect();

    let quit = harness.get_by_role_and_label(Role::Button, "Quit").rect();
    let [width, height] = WINDOW;

    assert!(
        (title.center().x - width / 2.0).abs() < 1.0,
        "the title {title:?} is not centred in {width}"
    );
    assert!(
        (quit.center().x - width / 2.0).abs() < 1.0,
        "Quit {quit:?} is not centred in {width}"
    );

    // The 96 px icon and its gaps stand above the title. The bound is that
    // stack's height at the KDE spacing.
    let (above, below) = (title.top(), height - quit.bottom());
    assert!(
        below > 16.0 && above > below && above - below < 160.0,
        "the state runs from {above} to {below} above the bottom"
    );
}

/// The main window saves its size under the same app id. This window
/// reads no saved state, so it opens at its own size.
#[test]
fn the_window_reads_no_saved_state_and_keeps_its_size_to_itself() {
    let options = options("garuda-toolbox");

    assert!(!options.persist_window);
    let file = options.persistence_path.expect("a storage file of its own");
    assert!(!file.exists(), "{}", file.display());
}
