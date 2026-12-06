//! `GRUB_DEFAULT=saved` with and without `GRUB_SAVEDEFAULT`.

use egui::accesskit::Role;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use toolbox_plan::GrubState;
use toolbox_state::boot::CurrentGrub;

use super::{DEFAULTS, Shown, grub_system, menu, page};
use crate::boot::Boot;

/// The capture with its default set to `saved`, plus `more` changes.
fn saved(more: impl FnOnce(String) -> String) -> Shown {
    let defaults = more(DEFAULTS.replace("GRUB_DEFAULT=0", "GRUB_DEFAULT=saved"));
    let mut snapshot = grub_system();
    snapshot.insert(CurrentGrub(GrubState::read(&defaults)));
    page(snapshot, Boot::showing(menu(), None, None))
}

/// Whether the default select is disabled, and the value it shows.
fn default_select(harness: &Shown) -> (bool, Option<String>) {
    let select = harness.get_by_role_and_label(Role::ComboBox, "Default entry");
    let node = select.accesskit_node();
    (node.is_disabled(), node.value())
}

/// The capture comments `GRUB_SAVEDEFAULT` out, so GRUB boots what
/// `grub-set-default` stored and another entry can still be picked.
#[test]
fn a_saved_default_that_is_not_remembered_can_be_changed() {
    let mut harness = saved(|defaults| defaults);

    assert_eq!(
        default_select(&harness),
        (false, Some("The saved entry".to_owned()))
    );
    assert!(
        harness
            .query_by_label_contains("the entry grub-set-default stored")
            .is_some()
    );

    harness.snapshot("boot/saved_dark");
}

/// Edge case: `GRUB_SAVEDEFAULT=true` uncommented in the capture.
#[test]
fn a_remembered_default_cannot_be_picked() {
    let harness =
        saved(|defaults| defaults.replace("#GRUB_SAVEDEFAULT=true", "GRUB_SAVEDEFAULT=true"));

    assert_eq!(
        default_select(&harness),
        (true, Some("The entry booted last".to_owned()))
    );
}
