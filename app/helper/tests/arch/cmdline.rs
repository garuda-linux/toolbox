//! The image has no Plymouth, so its step is checked only where it is
//! missing.

use std::fs;
use std::path::Path;

use toolbox_plan::protocol::Outcome;
use toolbox_plan::{KernelParameters, ParametersChange, PlymouthTheme, RootAction};

use super::common::TestResult;
use super::{apply, failed, restore, saved};

const CMDLINE: &str = "/etc/kernel/cmdline";
const BACKUP: &str = "/etc/kernel/cmdline.bak";
const FOLDER: &str = "/etc/kernel";
const SET_THEME: &str = "/usr/bin/plymouth-set-default-theme";

/// `/etc/kernel/cmdline` of the Garuda Lima image.
const IMAGE: &str = toolbox_state::testing::boot::KERNEL_CMDLINE;

#[test]
#[ignore = "needs the Arch container"]
fn the_kernel_cmdline_is_written_and_the_old_one_kept() -> TestResult {
    let made_folder = !Path::new(FOLDER).exists();
    let (cmdline, backup) = (saved(CMDLINE)?, saved(BACKUP)?);

    fs::create_dir_all(FOLDER)?;
    fs::write(CMDLINE, IMAGE)?;

    let image = KernelParameters::parse(IMAGE).ok_or("the image's command line parses")?;
    let parameters = ParametersChange::between(&image, &image.clone().without("quiet"));

    let first = apply(vec![RootAction::SetKernelCmdline {
        parameters: parameters.clone(),
    }]);

    let written = fs::read_to_string(CMDLINE);
    let kept = fs::read_to_string(BACKUP);
    let again = apply(vec![RootAction::SetKernelCmdline { parameters }]);

    restore(CMDLINE, cmdline.as_deref())?;
    restore(BACKUP, backup.as_deref())?;

    if made_folder {
        fs::remove_dir(FOLDER)?;
    }

    assert_eq!(first?, [Outcome::Succeeded]);
    assert_eq!(
        written?,
        "root=UUID=cd2fff21-4bb7-40f3-a158-406f545e11e6 rootflags=subvol=@ rw loglevel=3 console=tty0 console=ttyS0,115200\n"
    );
    assert_eq!(kept?, IMAGE);
    assert_eq!(again?, [Outcome::Skipped]);
    Ok(())
}

#[test]
#[ignore = "needs the Arch container"]
fn without_plymouth_selecting_a_theme_fails() -> TestResult {
    assert!(
        !Path::new(SET_THEME).exists(),
        "the image has Plymouth now, this test needs one without"
    );

    let outcomes = apply(vec![RootAction::SelectPlymouthTheme {
        theme: PlymouthTheme::new("bgrt")?,
    }])?;

    assert!(failed(&outcomes), "{outcomes:?}");
    Ok(())
}
