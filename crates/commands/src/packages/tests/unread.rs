//! A repository whose database is missing or broken.

use toolbox_cli::Exit;
use toolbox_cli::args::{PackageShow, Read};
use toolbox_core::ChangeSet;
use toolbox_plan::{PackageName, Toggle};
use toolbox_state::Snapshot;
use toolbox_state::packages::{PackageDetails, PackageIndex};
use toolbox_state::parts::{InstalledPackages, SyncPackages, UnreadRepositories};
use toolbox_system::{PackageIndexSource, ProbeError};

use super::super::{show, unread_note};
use super::{name, no_groups};
use crate::packages::change_onto;
use crate::testing::under_json;

/// Knows no package, and its index cannot be read.
struct Gone;

impl PackageIndexSource for Gone {
    fn index(&self) -> Result<PackageIndex, ProbeError> {
        Err(ProbeError::Unavailable)
    }

    fn details(&self, _package: &PackageName) -> Result<Option<PackageDetails>, ProbeError> {
        Ok(None)
    }
}

fn core_and_extra() -> UnreadRepositories {
    UnreadRepositories(vec!["core".to_owned(), "extra".to_owned()])
}

fn refusal(unread: UnreadRepositories) -> String {
    let mut system = Snapshot::default();
    system.insert(InstalledPackages::default());
    system.insert(SyncPackages([name("simp")].into()));
    system.insert(unread);

    let refused = change_onto(
        &[name("gimp")],
        Toggle::On,
        &system,
        &mut ChangeSet::default(),
    );

    refused.unwrap_err().message().to_owned()
}

#[test]
fn an_install_claims_nothing_about_a_repository_it_could_not_read() {
    assert_eq!(
        refusal(core_and_extra()),
        "`gimp` is in none of the repositories that could be read, see `packages search`\n\
         did you mean `simp`?"
    );
    assert_eq!(
        refusal(UnreadRepositories::default()),
        "`gimp` is in no configured repository, see `packages search`\ndid you mean `simp`?"
    );
}

#[test]
fn one_note_names_every_unread_repository() {
    let note = unread_note(&core_and_extra()).unwrap();

    assert!(note.contains("broken for: core, extra."), "{note}");
    assert_eq!(unread_note(&UnreadRepositories::default()), None);
}

#[test]
fn an_unread_index_claims_nothing_about_the_package() {
    let args = PackageShow {
        package: name("gimp"),
        aur: false,
        read: Read::default(),
    };

    let (exit, _, kept) = under_json(|out| show(&args, &Gone, &no_groups, out));
    let said = serde_json::to_string(&kept).unwrap();

    assert_eq!(exit, Exit::Unavailable);
    assert!(!said.contains("in no package database"), "{said}");
}
