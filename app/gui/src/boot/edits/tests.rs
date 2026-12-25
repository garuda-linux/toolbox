use toolbox_core::ChangeSet;
use toolbox_core::features::boot::edit::{Edit, EditCode};
use toolbox_core::features::boot::{Refusal, set_loader};
use toolbox_plan::LoaderDefault;
use toolbox_plan::sdboot::LoaderSetting;
use toolbox_state::Snapshot;

use crate::boot::Boot;
use crate::command::{AppCommand, BootCommand};
use crate::page::PageId;
use crate::page_service::PageService as _;

/// Without `/etc/default/grub` there is nothing to edit.
#[test]
fn an_edit_without_a_known_menu_is_refused_with_its_value() {
    let mut boot = Boot::default();

    let handled = boot.edit(
        Edit::AddParameter {
            text: "quiet".to_owned(),
            confirmed: false,
        },
        &ChangeSet::default(),
        &Snapshot::default(),
    );

    assert!(handled.queued().is_none());
    let refusal = boot.refusal().unwrap();
    assert_eq!(refusal.subject, "quiet");

    let dismissed = boot.receive(
        &AppCommand::DismissRefusal(PageId::Boot),
        &ChangeSet::default(),
        &Snapshot::default(),
    );

    assert!(dismissed.is_taken());
    assert!(boot.refusal().is_none());
}

/// The page greys the entries out while it remembers, but its menu may
/// have been read before the file changed.
#[test]
fn a_default_entry_beside_a_queued_remember_is_refused_on_the_page() {
    let mut changes = ChangeSet::default();
    let remember = LoaderSetting::Default(Some(LoaderDefault::saved()));
    set_loader(remember, &mut changes, &Snapshot::default()).unwrap();

    let mut boot = Boot::default();
    let entry = LoaderDefault::new("garuda-*-garuda.efi").unwrap();
    let handled = boot.receive(
        &AppCommand::Boot(BootCommand::Loader(LoaderSetting::Default(Some(entry)))),
        &changes,
        &Snapshot::default(),
    );

    assert!(handled.queued().is_none());
    assert_eq!(
        boot.refusal().unwrap().refusal,
        EditCode::Refused(Refusal::Remembers)
    );
}
