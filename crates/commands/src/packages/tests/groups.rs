use std::collections::BTreeSet;

use toolbox_cli::Exit;
use toolbox_cli::args::{Confirm, PackageInstall, PackageShow, Read};
use toolbox_plan::PackageName;
use toolbox_state::Snapshot;
use toolbox_state::parts::InstalledPackages;

use super::super::{InstallReads, install, no_group_removed, show};
use super::{Index, name, snapshot};
use crate::change::Refused;
use crate::out::Said;
use crate::testing::{NoAur, under_json};

/// `ipa-fonts` as the Garuda VM's repositories have it.
fn group(asked: &PackageName) -> BTreeSet<PackageName> {
    if asked.as_str() == "ipa-fonts" {
        ["otf-ipafont", "otf-ipaexfont", "otf-ipamjfont"]
            .map(name)
            .into()
    } else {
        BTreeSet::new()
    }
}

fn refused(packages: &[&str]) -> Refused {
    let args = PackageInstall {
        packages: packages.iter().copied().map(name).collect(),
        aur: false,
        confirm: Confirm::default(),
    };

    let reads = InstallReads {
        aur: &NoAur,
        group: &group,
    };

    install(&args, reads, &snapshot()).unwrap_err()
}

#[test]
fn a_group_is_named_as_one_with_its_packages() {
    let said = Refused::Unknown(
        "`ipa-fonts` is a group, name the packages you want of it: `otf-ipaexfont`, \
         `otf-ipafont`, `otf-ipamjfont`"
            .to_owned(),
    );

    assert_eq!(refused(&["ipa-fonts"]), said);
    assert_eq!(refused(&["inkscape", "ipa-fonts"]), said);
}

#[test]
fn a_name_that_is_no_group_stays_unknown() {
    assert_eq!(
        refused(&["nosuchgroupxyz", "ipa-fonts"]).message(),
        "`nosuchgroupxyz` is in no configured repository, see `packages search`"
    );
}

/// Only the installed packages of the group can go.
#[test]
fn a_group_to_remove_is_named_as_one_with_its_installed_packages() {
    let mut fonts = snapshot();
    let removed = |asked: &[&str], system: &Snapshot| {
        let asked: Vec<PackageName> = asked.iter().copied().map(name).collect();
        no_group_removed(&asked, &group, system)
    };

    assert_eq!(removed(&["ipa-fonts", "nosuchgroupxyz"], &fonts), Ok(()));

    fonts.insert(InstalledPackages(
        ["gimp", "otf-ipafont", "otf-ipaexfont"].map(name).into(),
    ));

    let said = "`ipa-fonts` is a group, name the packages of it to remove: `otf-ipaexfont`, \
                `otf-ipafont`";

    assert_eq!(
        removed(&["gimp", "ipa-fonts"], &fonts),
        Err(Refused::Unknown(said.to_owned()))
    );
}

#[test]
fn showing_a_group_names_its_packages() {
    let shown = |package: &str| {
        let args = PackageShow {
            package: name(package),
            aur: false,
            read: Read::default(),
        };

        let (exit, _, errors) = under_json(|out| show(&args, &Index, &group, out));
        assert_eq!(exit, Exit::Unavailable);
        errors
    };

    let said = Said::new(
        "`ipa-fonts` is a group, name the package of it to show: `otf-ipaexfont`, \
         `otf-ipafont`, `otf-ipamjfont`",
        None,
    );

    assert_eq!(shown("ipa-fonts"), [said]);
    assert_ne!(shown("nosuchgroupxyz"), []);
}
