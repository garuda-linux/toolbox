use super::packages;
use crate::action::RootAction;
use crate::action::testing::shown;
use crate::procedure::{Command, Invocation, Program};

#[test]
fn a_download_asks_pacman_as_if_the_old_package_were_gone() {
    let action = RootAction::DownloadPackages {
        packages: packages(&["pulseaudio-support"]),
        removed: packages(&["pipewire-support"]),
    };

    assert_eq!(
        action.procedure(),
        [Invocation::DownloadBeforeRemoval {
            preview: Command::new(Program::Pacman).args([
                "-Rs",
                "--print",
                "--print-format",
                "%n",
                "--",
                "pipewire-support"
            ]),
            run: Command::new(Program::Pacman).args([
                "-Sw",
                "--needed",
                "--noconfirm",
                "--dbpath",
                "/run/garuda-toolbox-helper.db",
                "--",
                "pulseaudio-support"
            ]),
        }]
    );
    assert_eq!(
        shown(&action),
        [
            "pacman -Sw --needed --noconfirm --dbpath /run/garuda-toolbox-helper.db -- pulseaudio-support  # before anything is removed, with the dependencies the removal takes along"
        ]
    );
}
