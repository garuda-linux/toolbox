use egui::accesskit::Role;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use toolbox_plan::sdboot::{LoaderSetting, LoaderTimeout};

use super::{LOADER_CONF, image_menu, loader, sent, shown};

/// Why a parameter stays reaches screen readers, not only the pointer.
#[test]
fn a_kept_parameter_tells_screen_readers_why_it_stays() {
    let harness = shown(image_menu(LOADER_CONF));
    let why = "rw cannot be removed, because the system does not start without it.";

    let kept = harness.get_by_label("rw");
    assert_eq!(kept.accesskit_node().description().as_deref(), Some(why));
}

/// systemd-boot takes more seconds than the field, and the user changed
/// nothing yet.
#[test]
fn a_timeout_above_the_fields_limit_queues_nothing_by_itself() {
    let conf = LOADER_CONF.replace("#timeout 3", "timeout 500");
    assert_ne!(conf, LOADER_CONF);
    let mut harness = shown(image_menu(&conf));

    harness.run();

    assert_eq!(sent(&harness), []);

    harness.get_by_label("One second less").scroll_to_me();
    harness.run();
    harness.get_by_label("One second less").click();
    harness.run();

    assert_eq!(
        sent(&harness),
        [loader(LoaderSetting::Timeout(Some(
            LoaderTimeout::Seconds(299)
        )))]
    );
}

#[test]
fn picking_seconds_again_keeps_their_number() {
    let conf = LOADER_CONF.replace("#timeout 3", "timeout 20");
    assert_ne!(conf, LOADER_CONF);
    let mut harness = shown(image_menu(&conf));
    let mode = harness.get_by_role_and_label(Role::ComboBox, "Menu timeout");
    mode.scroll_to_me();
    harness.run();
    harness
        .get_by_role_and_label(Role::ComboBox, "Menu timeout")
        .click();
    harness.run();
    harness
        .get_by_role_and_label(Role::ListBoxOption, "Seconds")
        .click();
    harness.run();

    assert_eq!(sent(&harness), []);
}
