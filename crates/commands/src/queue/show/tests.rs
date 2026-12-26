use toolbox_cli::Exit;
use toolbox_core::domains::{
    GrubDefaults, Locales, NewGroups, Packages, SystemUnitMasks, SystemUnits,
};
use toolbox_core::testing::Queue as _;
use toolbox_core::{ChangeSet, Domain as _, Queued, Summary};
use toolbox_plan::testing::grub::adds;
use toolbox_plan::{GrubSetting, LocaleEntry, Toggle};
use toolbox_services::queue::edit::Removal;
use toolbox_state::Snapshot;

use super::{ChangeRow, listing, pick, rows};

fn queue() -> ChangeSet {
    let snapshot = Snapshot::default();
    let mut changes = ChangeSet::default();
    changes.want::<Packages>("firefox".parse().unwrap(), Toggle::On, &snapshot);
    changes.want::<Packages>("cups".parse().unwrap(), Toggle::On, &snapshot);
    changes.want::<NewGroups>("cups".parse().unwrap(), Queued, &snapshot);
    changes
}

fn worded(summary: &Summary) -> String {
    format!("{} {}", summary.code.as_str(), summary.values.join(" "))
}

fn shown() -> Vec<ChangeRow> {
    rows(&queue().views(), worded)
}

#[test]
fn every_change_has_its_number_in_plan_order() {
    let rows = shown();

    let numbers: Vec<usize> = rows.iter().map(|row| row.number).collect();
    assert_eq!(numbers, [1, 2, 3]);
    assert!(rows.iter().all(|row| !row.change.is_empty()));
}

#[test]
fn a_number_picks_its_change() {
    let picked = pick(&shown(), &[], "3").unwrap();

    assert_eq!(picked, Removal::from(&shown()[2]));
}

#[test]
fn a_name_picks_the_one_change_with_it() {
    let picked = pick(&shown(), &[], "firefox").unwrap();

    assert_eq!(picked.key, "firefox");
}

#[test]
fn a_name_of_two_changes_wants_a_number() {
    let refused = pick(&shown(), &[], "cups").unwrap_err();

    assert_eq!(refused.exit(), Exit::Usage);
    assert!(refused.message().contains("number"));
}

#[test]
fn an_unknown_number_or_name_is_refused_with_a_hint() {
    assert_eq!(
        pick(&shown(), &[], "9").unwrap_err().exit(),
        Exit::Unavailable
    );

    let typo = pick(&shown(), &[], "firefx").unwrap_err();
    assert_eq!(typo.exit(), Exit::Unavailable);
    assert!(typo.message().contains("firefox"));
}

#[test]
fn the_list_counts_the_changes_and_points_at_apply() {
    let rows = shown();
    let listed = listing(&rows, false);

    assert_eq!(listed.title, "Queued");
    assert_eq!(listed.summary.as_deref(), Some("3 changes"));
    assert!(listed.hint.is_some_and(|hint| hint.contains("queue apply")));

    let in_window = listing(&rows, true);
    assert!(in_window.hint.is_some_and(|hint| hint.contains("window")));
}

#[test]
fn a_unit_named_without_its_type_is_picked_as_a_service() {
    let snapshot = Snapshot::default();
    let mut changes = queue();
    changes.want::<SystemUnits>("gtbdel.service".parse().unwrap(), Toggle::On, &snapshot);
    changes.want::<SystemUnitMasks>("gtbmask.service".parse().unwrap(), Toggle::On, &snapshot);
    let rows = rows(&changes.views(), worded);

    for (named, key) in [("gtbdel", "gtbdel.service"), ("gtbmask", "gtbmask.service")] {
        let picked = pick(&rows, &[], named).unwrap();

        assert_eq!(picked.key, key);
    }
}

/// Only units: a package whose name ends in `.service` is no unit.
#[test]
fn a_package_is_never_picked_by_a_name_without_service() {
    let snapshot = Snapshot::default();
    let mut changes = ChangeSet::default();
    changes.want::<Packages>("odd.service".parse().unwrap(), Toggle::On, &snapshot);
    let rows = rows(&changes.views(), worded);

    assert_eq!(
        pick(&rows, &[], "odd").unwrap_err().exit(),
        Exit::Unavailable
    );
}

/// The locale's key carries its character set, which no words print.
#[test]
fn a_language_is_picked_by_the_name_the_list_prints() {
    let snapshot = Snapshot::default();
    let mut changes = queue();
    changes.want::<Locales>(
        LocaleEntry::parse("fr_FR.UTF-8 UTF-8").unwrap(),
        Toggle::On,
        &snapshot,
    );
    let rows = rows(&changes.views(), worded);

    for named in ["fr_FR.UTF-8", "fr_FR.UTF-8 UTF-8"] {
        assert_eq!(pick(&rows, &[], named).unwrap().key, "fr_FR.UTF-8 UTF-8");
    }
}

#[test]
fn a_kernel_parameter_picks_the_change_that_lists_it() {
    let snapshot = Snapshot::default();
    let setting = GrubSetting::KernelParameters(adds("quiet gt4p=1"));

    let mut changes = queue();
    changes.want::<GrubDefaults>(setting.key(), setting, &snapshot);
    let rows = rows(&changes.views(), worded);

    for named in ["gt4p=1", "quiet gt4p=1"] {
        assert_eq!(pick(&rows, &[], named).unwrap().domain, GrubDefaults::ID);
    }

    let typo = pick(&rows, &[], "gt4p=").unwrap_err();
    assert!(typo.message().contains("gt4p=1"), "{typo:?}");
}

/// Otherwise `queue remove wheel` would ask for a number.
#[test]
fn a_changes_own_name_goes_before_one_that_only_mentions_it() {
    let snapshot = Snapshot::default();
    let mut changes = ChangeSet::default();
    changes.want::<Packages>("wheel".parse().unwrap(), Toggle::On, &snapshot);
    let mut rows = rows(&changes.views(), worded);
    rows.push(ChangeRow {
        number: 2,
        domain: "memberships",
        key: "ada:wheel".to_owned(),
        change: "Add ada to wheel".to_owned(),
        cut_off: false,
        names: vec!["ada".to_owned(), "wheel".to_owned()],
    });

    assert_eq!(pick(&rows, &[], "wheel").unwrap().domain, Packages::ID);
    assert_eq!(pick(&rows, &[], "ada").unwrap().domain, "memberships");
}

#[test]
fn a_change_is_picked_by_the_line_the_list_prints() {
    let rows = shown();

    for row in &rows {
        assert_eq!(pick(&rows, &[], &row.change).unwrap(), Removal::from(row));
    }
}

/// Two left out changes of one name have no numbers to tell them apart.
#[test]
fn a_name_a_left_out_change_shares_takes_nothing_back() {
    let (firefox, cups): (Vec<_>, Vec<_>) =
        shown().into_iter().partition(|row| row.key == "firefox");

    assert_eq!(pick(&cups, &firefox, "firefox").unwrap().key, "firefox");

    let refused = pick(&firefox, &cups, "cups").unwrap_err();
    assert_eq!(refused.exit(), Exit::Usage);
    assert!(refused.message().contains("all its words"));

    for row in &cups {
        assert_eq!(
            pick(&firefox, &cups, &row.change).unwrap(),
            Removal::from(row)
        );
    }

    let both = pick(&cups[..1], &cups[1..], "cups").unwrap_err();
    assert_eq!(both.exit(), Exit::Usage);
}

/// "Delete user ada" is left out while "ada into wheel" stays queued.
#[test]
fn a_left_out_change_of_that_name_goes_before_a_queued_one_that_mentions_it() {
    let row = |key: &str, names: &[&str]| ChangeRow {
        number: 1,
        domain: "any",
        key: key.to_owned(),
        change: format!("change {key}"),
        cut_off: false,
        names: names.iter().map(ToString::to_string).collect(),
    };

    let queued = [row("ada wheel", &["ada", "wheel"])];
    let left_out = [row("ada", &["ada"])];

    assert_eq!(pick(&queued, &left_out, "ada").unwrap().key, "ada");
    assert_eq!(pick(&queued, &left_out, "wheel").unwrap().key, "ada wheel");
}
