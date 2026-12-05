use crate::RootAction;
use crate::action::testing::shown;
use crate::action::{Questions, RemoteAction};
use crate::procedure::{Invocation, PrintedFailure};

fn reset_audio(questions: Questions) -> RootAction {
    RootAction::GarudaUpdateRemote {
        action: RemoteAction::ResetAudio,
        questions,
    }
}

/// The script finds the user whose audio it resets by `SUDO_UID` or
/// `PKEXEC_UID`. The helper's clean environment has neither, so the
/// helper names its caller there.
#[test]
fn reset_audio_names_the_caller_and_fails_when_the_script_finds_none() {
    assert_eq!(
        shown(&reset_audio(Questions::Asked)),
        [
            "GARUDA_UPDATE_TOOLBOX=1 PKEXEC_UID=<caller> garuda-update remote reset-audio  \
             # fails when the script finds no user to reset the audio of"
        ]
    );
    assert_eq!(
        shown(&reset_audio(Questions::Answered)),
        [
            "GARUDA_UPDATE_TOOLBOX=1 PACMAN_NOCONFIRM=1 PKEXEC_UID=<caller> garuda-update remote \
             reset-audio  # fails when the script finds no user to reset the audio of"
        ]
    );
}

#[test]
fn reset_audio_fails_on_the_scripts_own_words() {
    let procedure = reset_audio(Questions::Asked).procedure();

    let [
        Invocation::RunUnlessPrinted {
            command,
            failure: PrintedFailure { marker, means: _ },
        },
    ] = procedure.as_slice()
    else {
        panic!("{procedure:?}");
    };

    assert_eq!(*marker, "Could not detect sudo user.");
    assert_eq!(command.caller_variable(), Some("PKEXEC_UID"));
}

/// The other scripts name no user, so no other root step learns the uid.
#[test]
fn no_other_remote_repair_gets_the_caller() {
    for action in [
        RemoteAction::Fix,
        RemoteAction::Keyring,
        RemoteAction::FullFix,
        RemoteAction::ResetSnapper,
        RemoteAction::Reinstall,
    ] {
        let procedure = RootAction::GarudaUpdateRemote {
            action,
            questions: Questions::Asked,
        }
        .procedure();

        let [Invocation::Run(command)] = procedure.as_slice() else {
            panic!("{procedure:?}");
        };

        assert_eq!(command.caller_variable(), None, "{action:?}");
    }
}
