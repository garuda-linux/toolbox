//! Files move to a new folder, never into or around the one they lie in.

use serde_json::json;
use toolbox_plan::{HomeDirectory, HomeFiles};
use toolbox_text::OutsideText;

use super::super::{Refusal, recheck};
use super::home::{change, home, living_in, set_home};
use super::snapshot;
use crate::domains::{HomeFolders, all};
use crate::test_support::{count, restore_saved, user_name};
use crate::{ChangeSet, Snapshot, planned};

fn grace_in(home: &Result<HomeDirectory, OutsideText>) -> Snapshot {
    living_in(snapshot(), "grace", home)
}

#[test]
fn no_files_move_into_or_around_the_home_they_lie_in() {
    let grace = user_name("grace");

    for now in [
        Ok(home("/srv/people/grace")),
        Err(toolbox_text::plain("/srv/people/grace/")),
    ] {
        let snapshot = grace_in(&now);

        for (path, overlaps) in [
            ("/srv/people/grace/sub", true),
            ("/srv/people/grace/deep/sub", true),
            ("/srv/people", true),
            ("/srv/people/graceful", false),
            ("/srv/people/hopper", false),
        ] {
            let mut changes = ChangeSet::default();
            let moved = set_home(
                &grace,
                change(path, HomeFiles::Move),
                &mut changes,
                &snapshot,
            );

            let answer = if overlaps {
                Err(Refusal::HomeOverlapsOwn)
            } else {
                Ok(())
            };

            assert_eq!(moved, answer, "{path}");
            assert_eq!(changes.is_empty(), overlaps, "{path}");

            let entry = change(path, HomeFiles::Leave);
            assert_eq!(
                set_home(&grace, entry, &mut changes, &snapshot),
                Ok(()),
                "{path}"
            );
        }
    }
}

#[test]
fn a_restored_move_into_or_around_the_own_home_goes() {
    let snapshot = grace_in(&Ok(home("/srv/people/grace")));

    for (path, files, dropped) in [
        ("/srv/people/grace/sub", "move", true),
        ("/srv/people", "move", true),
        ("/srv/people/grace/sub", "leave", false),
    ] {
        let wish = json!({ "home": path, "files": files });
        let mut changes = restore_saved(&[("home-folders", json!("grace"), wish)]);

        assert_eq!(
            count(recheck(&mut changes, &snapshot)),
            Some(usize::from(dropped)),
            "{path} {files}"
        );
        assert_eq!(changes.is_empty(), dropped, "{path} {files}");
    }
}

/// The account names the new home already, so only the queue still knows
/// where the helper has to look for the files.
#[test]
fn a_cut_move_stays_queued_with_the_folder_it_started_from() {
    let grace = user_name("grace");
    let mut changes = ChangeSet::default();
    let moving = change("/srv/grace", HomeFiles::Move);
    set_home(&grace, moving, &mut changes, &snapshot()).unwrap();
    let (_, owners) = planned(&changes);
    changes.started(&owners);

    let met = living_in(snapshot(), "grace", &Ok(home("/srv/grace")));
    let mut restored = ChangeSet::default();
    let problems = all().restore(&mut restored, &changes.to_saved(), &met);
    assert!(problems.is_empty(), "{problems:?}");
    restored.reconcile(&met);

    assert_eq!(count(recheck(&mut restored, &met)), Some(0));
    let kept = restored.wish::<HomeFolders>(&grace).unwrap();
    assert_eq!(kept.from, Some(home("/home/grace")));
}
