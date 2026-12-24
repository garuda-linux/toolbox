use std::collections::BTreeSet;

use toolbox_fs::testing::make_fifo;
use toolbox_plan::PackageName;

use super::super::groups::{PacmanGroups, parse_group};
use super::fixture::System;
use crate::error::{ProbeError, SourceError};
use crate::test_support::fake_program;

/// `pacman -Sg ipa-fonts` in the Garuda VM.
const GROUP: &str = include_str!("../fixtures/live/pacman-sg-ipa-fonts.stdout");
/// What `pacman -Sg nosuchgroupxyz` writes to standard error there. It
/// exits with 1.
const NO_GROUP: &str = include_str!("../fixtures/live/pacman-sg-missing.stderr");

fn name(text: &str) -> PackageName {
    PackageName::new(text).unwrap()
}

#[test]
fn a_group_lists_its_packages() {
    assert_eq!(
        parse_group(GROUP).into_iter().collect::<Vec<_>>(),
        ["otf-ipaexfont", "otf-ipafont", "otf-ipamjfont"].map(name)
    );
}

#[test]
fn a_name_that_is_no_group_has_no_packages() {
    // The quotes of the capture would end the ones of the fake script.
    let (_folder, fake) = fake_program("", &NO_GROUP.replace('\'', "'\\''"), 1);

    assert_eq!(
        PacmanGroups::with_program(fake, None).packages_of(&name("nosuchgroupxyz")),
        Ok(BTreeSet::new())
    );
}

#[test]
fn a_pacman_that_fails_otherwise_is_a_failure() {
    let (_folder, fake) = fake_program("", "error: failed to initialize alpm library", 1);

    assert!(
        PacmanGroups::with_program(fake, None)
            .packages_of(&name("ipa-fonts"))
            .is_err_and(|error| error.is_failure())
    );
    assert_eq!(
        PacmanGroups::with_program("/nonexistent/pacman", None).packages_of(&name("ipa-fonts")),
        Err(ProbeError::Unavailable)
    );
}

#[test]
fn pacman_is_not_asked_while_a_database_is_a_pipe() {
    let system = System::new(&["core", "extra"]);
    system.sync("core", &["bash"]);
    make_fifo(&system.sync_file("extra"));
    let (_folder, fake) = fake_program(GROUP, "", 0);

    let groups = PacmanGroups::with_program(fake, Some(system.config()));

    assert_eq!(
        groups.packages_of(&name("ipa-fonts")),
        Err(ProbeError::Failed(SourceError::NotAFile {
            path: system.sync_file("extra")
        }))
    );
}
