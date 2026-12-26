//! Each `pacman -R` of a root action runs behind a check of the names
//! pacman resolves, since a name of the request can be a group.

use super::root_actions::every_root_action;
use crate::RootAction;
use crate::procedure::Invocation;

/// How a part of a step relates to the protected list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Check {
    /// Of the names the request holds and of what pacman makes of them.
    Named,
    /// Of what a query lists. The request names nothing.
    Listed,
    Missing,
}

fn check(invocation: &Invocation) -> Check {
    match invocation {
        Invocation::RunUnlessItRemovesProtected { preview: _, run: _ }
        | Invocation::DownloadBeforeRemoval { preview: _, run: _ }
        | Invocation::RunWithOrphansFrom { query: _, run: _ } => Check::Named,
        Invocation::RunWithTargetsFrom { query: _, run: _ } => Check::Listed,
        Invocation::Run(_)
        | Invocation::RunRegardless(_)
        | Invocation::RunAccepting {
            command: _,
            accepted: _,
        }
        | Invocation::RunUnlessPrinted {
            command: _,
            failure: _,
        }
        | Invocation::RunWithUnmetFrom { test: _, run: _ }
        | Invocation::Builtin(_)
        | Invocation::WatchStart(_)
        | Invocation::Always(_)
        | Invocation::Cleanup {
            command: _,
            leftover: _,
            undoes: _,
        }
        | Invocation::Feed {
            command: _,
            input: _,
        } => Check::Missing,
    }
}

fn removes_packages(shown: &str) -> bool {
    let mut words = shown.split(' ').skip_while(|word| *word != "pacman");
    words.any(|word| word.starts_with("-R") || word == "--remove")
}

#[test]
fn every_pacman_removal_runs_behind_a_check() {
    let mut removing = Vec::new();

    for action in every_root_action() {
        for invocation in action.procedure() {
            if removes_packages(&invocation.command()) {
                assert_ne!(check(&invocation), Check::Missing, "{action:?}");
                removing.push(action.clone());
            }
        }
    }

    assert!(
        matches!(
            removing.as_slice(),
            [
                RootAction::RemovePackages { packages: _ },
                RootAction::MakeRoom { packages: _ },
                RootAction::RemoveOrphans,
                RootAction::RemoveMakeDependencies { packages: _ },
            ]
        ),
        "{removing:?}"
    );
}

/// The request is refused before its first step only for the names
/// `removed_packages` gives.
#[test]
fn an_action_tells_the_packages_its_checked_parts_remove() {
    for action in every_root_action() {
        let checked = action
            .procedure()
            .iter()
            .any(|invocation| check(invocation) == Check::Named);

        assert_eq!(action.removed_packages().is_some(), checked, "{action:?}");
    }
}
