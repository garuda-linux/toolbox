use egui_kittest::kittest::Queryable as _;
use toolbox_core::ChangeSet;
use toolbox_core::features::boot;
use toolbox_plan::{DefaultEntry, GrubMenu, GrubPlatform, GrubSetting, GrubState, MenuEntryId};
use toolbox_services::boot_menu::Menu;
use toolbox_state::Snapshot;
use toolbox_state::boot::CurrentGrub;
use toolbox_system::MenuRead;

use super::launch;
use crate::app::Setup;
use crate::boot::Boot;
use crate::queue::Queue;
use crate::testing::captures::GRUB_CFG;

#[test]
fn the_list_of_changes_names_a_boot_entry_by_its_title_once_the_menu_is_read() {
    let mut snapshot = Snapshot::default();
    let defaults = toolbox_plan::testing::grub::INSTALLED_DEFAULT_GRUB;
    snapshot.insert(CurrentGrub(GrubState::read(defaults)));

    let menu = GrubMenu::for_platform(GRUB_CFG, GrubPlatform::Efi);
    let id: MenuEntryId = menu.entries.first().unwrap().id.clone();
    let by_id = format!("Start {id} by default");
    let entry = GrubSetting::Default(DefaultEntry::Entry(id));

    let mut changes = ChangeSet::default();
    boot::set(entry, &mut changes, &snapshot).unwrap();

    let mut harness = launch(Setup {
        queue: Queue::in_memory(changes),
        ..Setup::default()
    });

    harness.state_mut().changes_ui.open = true;
    harness.run_steps(5);
    assert!(harness.query_by_label(&by_id).is_some());

    harness.state_mut().services.boot =
        Boot::showing(Menu::Read(MenuRead::Known(menu)), None, None);
    harness.run_steps(5);
    assert!(
        harness
            .query_by_label("Start Garuda Linux by default")
            .is_some()
    );
    assert!(harness.query_by_label(&by_id).is_none());
}
