use toolbox_core::ChangeSet;
use toolbox_core::features::boot::edit::Edit;
use toolbox_state::Snapshot;

use crate::boot::Boot;
use crate::command::AppCommand;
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
