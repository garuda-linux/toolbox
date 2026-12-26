mod aur;
mod fixtures;

use serde_json::json;
use toolbox_plan::{LocaleEntry, Toggle};
use toolbox_state::locales::EnabledLocales;
use toolbox_state::parts::InstalledPackages;

use super::{Domains, RestoreError, SAVED_VERSION, SavedChange, SavedChanges};
use crate::domains::{Groups, Locales, NewGroups, Packages};
use crate::test_support::{membership, package};
use crate::{ChangeSet, Outcome, Queued, Snapshot, StepEnd, planned};

fn domains() -> Domains {
    Domains::default()
        .with::<Packages>()
        .with::<Groups>()
        .with::<Locales>()
}

#[test]
fn queued_changes_survive_a_save_and_restore() {
    let mut changes = ChangeSet::default();
    changes.want::<Packages>(package("mpv"), Toggle::On, &Snapshot::default());
    changes.want::<Groups>(
        membership("ada", "docker"),
        Toggle::Off,
        &Snapshot::default(),
    );

    let json = serde_json::to_string(&changes.to_saved()).unwrap();
    let saved: SavedChanges = serde_json::from_str(&json).unwrap();
    let mut restored = ChangeSet::default();
    let problems = domains().restore(&mut restored, &saved, &Snapshot::default());

    assert!(problems.is_empty(), "{problems:?}");
    assert_eq!(restored.views(), changes.views());
}

#[test]
fn the_saved_form_is_plain_json() {
    let mut changes = ChangeSet::default();
    changes.want::<Packages>(package("mpv"), Toggle::On, &Snapshot::default());

    assert_eq!(
        serde_json::to_value(changes.to_saved()).unwrap(),
        json!({
            "version": SAVED_VERSION,
            "changes": [{ "domain": "packages", "item": "mpv", "wish": "on" }],
        })
    );
}

#[test]
fn a_change_the_system_meanwhile_fulfils_is_not_restored() {
    let mut changes = ChangeSet::default();
    changes.want::<Packages>(package("mpv"), Toggle::On, &Snapshot::default());
    let saved = changes.to_saved();
    let mut snapshot = Snapshot::default();
    snapshot.insert(InstalledPackages([package("mpv")].into()));

    let mut restored = ChangeSet::default();
    domains().restore(&mut restored, &saved, &snapshot);

    assert!(restored.is_empty());
}

#[test]
fn unknown_domains_and_invalid_items_are_skipped_and_reported() {
    let saved = SavedChanges {
        version: SAVED_VERSION,
        changes: vec![
            SavedChange {
                domain: "kernels".to_owned(),
                item: json!("linux"),
                wish: json!("on"),
                outcome: Outcome::Untried,
            },
            SavedChange {
                domain: "packages".to_owned(),
                item: json!("-Syu"),
                wish: json!("on"),
                outcome: Outcome::Untried,
            },
            SavedChange {
                domain: "packages".to_owned(),
                item: json!("vlc"),
                wish: json!("on"),
                outcome: Outcome::Untried,
            },
        ],
    };

    let mut restored = ChangeSet::default();

    let problems = domains().restore(&mut restored, &saved, &Snapshot::default());

    assert_eq!(restored.len(), 1);
    assert_eq!(problems.len(), 2);
    assert!(
        matches!(&problems[0], RestoreError::UnknownDomain(domain) if domain == "kernels"),
        "{problems:?}"
    );
    assert!(matches!(
        problems.get(1),
        Some(RestoreError::Malformed { domain, error: _ }) if domain == "packages"
    ));
}

#[test]
fn a_file_of_another_version_restores_nothing() {
    let saved = SavedChanges {
        version: SAVED_VERSION + 1,
        changes: Vec::new(),
    };

    let mut restored = ChangeSet::default();

    let problems = domains().restore(&mut restored, &saved, &Snapshot::default());

    assert!(
        matches!(problems[..], [RestoreError::Version(version)] if version == SAVED_VERSION + 1),
        "{problems:?}"
    );
}

#[test]
fn work_to_do_is_saved_without_a_wish() {
    let mut changes = ChangeSet::default();
    changes.want::<NewGroups>(
        crate::test_support::group_name("crafts"),
        Queued,
        &Snapshot::default(),
    );

    assert_eq!(
        serde_json::to_value(changes.to_saved()).unwrap(),
        json!({
            "version": SAVED_VERSION,
            "changes": [{ "domain": "new-groups", "item": "crafts", "wish": null }],
        })
    );
}

#[test]
fn a_failed_change_comes_back_failed_although_the_system_shows_it() {
    let locale = LocaleEntry::parse("de_DE.UTF-8 UTF-8").unwrap();
    let mut changes = ChangeSet::default();
    changes.want::<Locales>(locale.clone(), Toggle::On, &Snapshot::default());
    let (_, owners) = planned(&changes);
    changes.finished(&owners, |_| StepEnd::Badly);
    let mut snapshot = Snapshot::default();
    snapshot.insert(EnabledLocales([locale].into()));

    let json = serde_json::to_string(&changes.to_saved()).unwrap();
    let mut restored = ChangeSet::default();
    domains().restore(
        &mut restored,
        &serde_json::from_str(&json).unwrap(),
        &snapshot,
    );

    assert_eq!(restored.views(), changes.views());
    assert_eq!(
        serde_json::to_value(changes.to_saved()).unwrap()["changes"][0]["outcome"],
        json!({ "failed": { "step": 1_u32 } })
    );
}

#[test]
fn a_change_that_did_not_run_is_saved_as_untried() {
    let change = SavedChange {
        domain: "packages".to_owned(),
        item: json!("vlc"),
        wish: json!("on"),
        outcome: Outcome::NotRun,
    };

    assert_eq!(
        serde_json::to_value(change).unwrap(),
        json!({ "domain": "packages", "item": "vlc", "wish": "on" })
    );
}

/// The app leaves an untried outcome out of the file.
#[test]
fn a_change_saved_without_an_outcome_is_untried() {
    let saved: SavedChanges = serde_json::from_value(json!({
        "version": SAVED_VERSION,
        "changes": [{ "domain": "packages", "item": "mpv", "wish": "on" }],
    }))
    .unwrap();

    assert_eq!(saved.changes[0].outcome, Outcome::Untried);
}

/// A field the app does not know is refused, so a change with a value the
/// app would drop is never read as a change without it.
#[test]
fn a_saved_change_with_an_unknown_field_is_refused() {
    let text = json!({
        "version": SAVED_VERSION,
        "changes": [{ "domain": "packages", "item": "mpv", "wish": "on", "run": "now" }],
    })
    .to_string();

    assert!(matches!(
        SavedChanges::parse(&text),
        Err(RestoreError::Unreadable(_))
    ));
}

/// Another version may have changed the shape, the version is still the
/// reason to report.
#[test]
fn a_file_of_another_shape_reports_its_version() {
    let text = json!({ "version": SAVED_VERSION + 1, "queue": [] }).to_string();

    assert!(matches!(
        SavedChanges::parse(&text),
        Err(RestoreError::Version(version)) if version == SAVED_VERSION + 1
    ));
}

#[test]
fn a_saved_queue_parses_as_it_was_written() {
    let mut changes = ChangeSet::default();
    changes.want::<Packages>(package("mpv"), Toggle::On, &Snapshot::default());
    let text = serde_json::to_string(&changes.to_saved()).unwrap();

    assert_eq!(SavedChanges::parse(&text).unwrap(), changes.to_saved());
}

#[test]
fn text_that_is_no_queue_is_unreadable() {
    assert!(matches!(
        SavedChanges::parse("{\"version\":"),
        Err(RestoreError::Unreadable(_))
    ));
}

/// A file edited by hand could pair an operation with another's task.
#[test]
fn a_wish_for_another_item_is_refused() {
    let domains = Domains::default().with::<crate::features::maintenance::Operations>();

    let saved = SavedChanges {
        version: SAVED_VERSION,
        changes: vec![SavedChange {
            domain: "operations".to_owned(),
            item: json!("remove-orphans"),
            wish: json!({ "kind": "refresh-keyring" }),
            outcome: Outcome::Untried,
        }],
    };

    let mut restored = ChangeSet::default();

    let problems = domains.restore(&mut restored, &saved, &Snapshot::default());

    assert!(
        matches!(&problems[..], [RestoreError::WishMismatch { domain }] if domain == "operations"),
        "{problems:?}"
    );
    assert!(restored.is_empty());
}

/// The file of the release before `started` was saved.
#[test]
fn a_file_of_version_nine_is_read_as_it_is() {
    let nine = r#"{"version":9,"changes":[
        {"domain":"packages","item":"firefox","wish":"on"},
        {"domain":"packages","item":"vlc","wish":"on","outcome":{"failed":{"step":2}}}
    ]}"#;

    let read = SavedChanges::parse(nine).unwrap();
    let ten = nine.replace("\"version\":9", "\"version\":10");

    assert_eq!(read, SavedChanges::parse(&ten).unwrap());
    assert_eq!(read.changes.len(), 2);
}
