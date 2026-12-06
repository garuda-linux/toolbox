use crate::action::testing::units;
use crate::{
    Area, PlannedAction, Questions, RemoteAction, RootAction, Toggle, UnitOperation, UserAction,
};

/// The commands of these steps hold the helper's placeholders, their
/// labels do not (finding B74).
#[test]
fn a_step_with_placeholders_in_its_command_has_a_plain_label() {
    let grub = PlannedAction::Root(RootAction::GenerateGrubConfig);
    let audio = PlannedAction::Root(RootAction::GarudaUpdateRemote {
        action: RemoteAction::ResetAudio,
        questions: Questions::Asked,
    });

    assert!(grub.command_lines()[0].contains("<locale.conf>"));
    assert!(audio.command_lines()[0].contains("<caller>"));
    assert_eq!(grub.label(), "Generate the GRUB menu");
    assert_eq!(audio.label(), "Reset the audio");
}

#[test]
fn a_user_step_is_labelled_too() {
    assert_eq!(
        PlannedAction::User(UserAction::UpgradeAur).label(),
        "Update AUR packages"
    );
}

#[test]
fn a_label_follows_the_operation_or_the_switch() {
    let restart = RootAction::ControlUnits {
        operation: UnitOperation::Restart,
        units: units(&["sshd.service"]),
    };

    let stop = UserAction::ControlUserUnits {
        operation: UnitOperation::Stop,
        units: units(&["pipewire.service"]),
    };

    assert_eq!(restart.label(), "Restart services");
    assert_eq!(stop.label(), "Stop user services");
    assert_eq!(
        RootAction::SetHblock {
            enabled: Toggle::On
        }
        .label(),
        "Turn on hblock"
    );
    assert_eq!(
        RootAction::SetHblock {
            enabled: Toggle::Off
        }
        .label(),
        "Turn off hblock"
    );
    assert_eq!(
        RootAction::GarudaUpdateRemote {
            action: RemoteAction::ResetAudio,
            questions: Questions::Asked,
        }
        .label(),
        "Reset the audio"
    );
}

#[test]
fn each_step_names_its_area() {
    assert_eq!(
        PlannedAction::Root(RootAction::GenerateGrubConfig).area(),
        Area::Boot
    );
    assert_eq!(
        PlannedAction::User(UserAction::GarudaHealth).area(),
        Area::Diagnostics
    );
    assert_eq!(
        PlannedAction::Root(RootAction::RemoveOrphans).area(),
        Area::Packages
    );
}
