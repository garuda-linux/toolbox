use toolbox_plan::{GrubState, GrubTimeout, InvalidNameError, NameKind, Reason, Toggle};
use toolbox_state::boot::CurrentGrub;

use super::{BootEditError, Edit, edit, rule};
use crate::features::RefusalText as _;
use crate::features::boot::view::Page;
use crate::features::boot::{Flag, Refusal};
use crate::{ChangeSet, Snapshot};

fn grub() -> Snapshot {
    let mut snapshot = Snapshot::default();
    snapshot.insert(CurrentGrub(GrubState::read(
        toolbox_plan::testing::grub::LIMA_DEFAULT_GRUB,
    )));
    snapshot
}

fn code(change: Edit) -> &'static str {
    edit(change, &mut ChangeSet::default(), &grub())
        .map_or_else(|problem| problem.code().code(), |()| "")
}

fn add(text: &str) -> Edit {
    Edit::AddParameter {
        text: text.to_owned(),
        confirmed: false,
    }
}

#[test]
fn broken_values_name_their_rule() {
    assert_eq!(code(Edit::Default(String::new())), "empty");
    assert_eq!(code(Edit::Timeout(301)), "invalid");
    assert_eq!(code(add("a b")), "invalid-character");
    assert_eq!(
        code(Edit::Background(Some("/etc/passwd".to_owned()))),
        "wrong-type"
    );
    assert_eq!(
        code(Edit::Theme(Some("/etc/passwd".to_owned()))),
        "wrong-type"
    );
}

#[test]
fn good_values_are_queued() {
    let mut changes = ChangeSet::default();
    let snapshot = grub();

    assert_eq!(edit(Edit::Timeout(10), &mut changes, &snapshot), Ok(()));
    assert_eq!(edit(add("loglevel=3"), &mut changes, &snapshot), Ok(()));
    assert_eq!(
        edit(Edit::Flag(Flag::SysRq, Toggle::On), &mut changes, &snapshot),
        Ok(())
    );
    assert!(!changes.is_empty());
}

#[test]
fn an_empty_path_takes_the_picture_away() {
    assert_eq!(code(Edit::Background(None)), "");
    assert_eq!(code(Edit::Theme(None)), "");
}

#[test]
fn without_grub_every_edit_is_refused() {
    let problem = edit(
        Edit::Submenus(Toggle::Off),
        &mut ChangeSet::default(),
        &Snapshot::default(),
    );

    assert_eq!(problem, Err(BootEditError::Refused(Refusal::Unavailable)));
    assert_eq!(
        problem.unwrap_err().code().text_id(),
        Some("boot-refused-unavailable")
    );
}

#[test]
fn every_broken_rule_has_its_code() {
    let refused = |reason| rule(&InvalidNameError::new(NameKind::Package, "x", reason)).code();

    assert_eq!(refused(Reason::Empty), "empty");
    assert_eq!(refused(Reason::TooLong { max: 8 }), "too-long");
    assert_eq!(refused(Reason::InvalidStart('-')), "invalid-character");
    assert_eq!(refused(Reason::InvalidCharacter(' ')), "invalid-character");
    assert_eq!(refused(Reason::InvalidComponent), "invalid-path");
    assert_eq!(refused(Reason::WrongFileType), "wrong-type");
    assert_eq!(refused(Reason::UnknownUnitType), "invalid");
    assert_eq!(refused(Reason::UnknownDevice), "invalid");
}

#[test]
fn an_edit_names_the_value_a_refusal_shows() {
    assert_eq!(add("a b").value(), "a b");
    assert_eq!(Edit::Timeout(301).value(), "301");
    assert_eq!(Edit::Submenus(Toggle::On).value(), "");
}

/// `init=/bin/sh` boots into a root shell, so the page asks first.
#[test]
fn a_risky_parameter_waits_for_a_confirm() {
    let mut changes = ChangeSet::default();
    let snapshot = grub();
    let asked = |confirmed| Edit::AddParameter {
        text: "init=/bin/sh".to_owned(),
        confirmed,
    };

    assert_eq!(code(asked(false)), "needs-confirm");
    assert_eq!(
        edit(asked(false), &mut changes, &snapshot),
        Err(BootEditError::NeedsConfirm)
    );
    assert!(changes.is_empty());
    assert_eq!(edit(asked(true), &mut changes, &snapshot), Ok(()));
    assert!(!changes.is_empty());
}

#[test]
fn only_a_risky_parameter_asks_instead_of_refusing() {
    assert!(BootEditError::NeedsConfirm.code().needs_confirm());
    assert!(!BootEditError::OutOfRange.code().needs_confirm());
}

/// GRUB's -1 is the menu that waits for a key. No other negative number
/// is written.
#[test]
fn a_timeout_of_minus_one_queues_waiting_for_a_key() {
    let mut changes = ChangeSet::default();
    let snapshot = grub();

    assert_eq!(edit(Edit::Timeout(-1), &mut changes, &snapshot), Ok(()));
    assert_eq!(
        Page::read(&snapshot, &changes).timeout(),
        Some(GrubTimeout::WaitForKey)
    );
    assert_eq!(code(Edit::Timeout(-2)), "invalid");
}

/// The page shows the entry booted last in place of **Default entry**.
#[test]
fn the_default_entry_waits_until_remember_is_off() {
    let mut state = GrubState::read(toolbox_plan::testing::grub::LIMA_DEFAULT_GRUB);
    state.save_default = Toggle::On;
    let mut snapshot = Snapshot::default();
    snapshot.insert(CurrentGrub(state));
    let mut changes = ChangeSet::default();

    assert_eq!(
        edit(Edit::Default("garuda".to_owned()), &mut changes, &snapshot),
        Err(BootEditError::Refused(Refusal::Remembers))
    );
    assert!(changes.is_empty());

    edit(
        Edit::Remember {
            on: Toggle::Off,
            fallback: "garuda".to_owned(),
        },
        &mut changes,
        &snapshot,
    )
    .unwrap();

    assert_eq!(
        edit(Edit::Default("garuda".to_owned()), &mut changes, &snapshot),
        Ok(())
    );
}
