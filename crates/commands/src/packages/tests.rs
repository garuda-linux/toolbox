mod groups;
mod kept;
mod left_out;
mod needed;
mod queued;
mod unread;

use std::collections::BTreeSet;

use toolbox_cli::Exit;
use toolbox_cli::args::{Confirm, PackageArgs, PackageShow, PackagesOnly, PackagesSearch, Read};
use toolbox_core::plan;
use toolbox_plan::{PackageName, Plan, PlannedAction, RootAction, Toggle};
use toolbox_state::Snapshot;
use toolbox_state::packages::{
    IndexEntry, InstallReason, Installed, LocalNode, Origin, PackageDetails, PackageGraph,
    PackageIndex,
};
use toolbox_state::parts::{InstalledPackages, SyncPackages, UnreadRepositories};
use toolbox_system::{PackageIndexSource, ProbeError};

use super::rows::OptionalRow;
use super::{PackageInfo, found, info_text, listing};
use crate::change::Refused;
use crate::out::{Out, OutputSettings};

/// gimp installed with its leftover dependency, inkscape on offer.
struct Index;

impl PackageIndexSource for Index {
    fn index(&self) -> Result<PackageIndex, ProbeError> {
        let entry = |text: &str, installed: Option<InstallReason>| IndexEntry {
            name: name(text),
            description: toolbox_text::plain(&format!("About {text}")),
            version: "1.0-1".to_owned(),
            origin: Origin::Repository("extra".to_owned()),
            size: 2048,
            installed: installed.map(|reason| Installed {
                version: "1.0-1".to_owned(),
                reason,
            }),
        };

        let node = |text: &str, optional: &[&str], reason: InstallReason| LocalNode {
            name: name(text),
            depends: Vec::new(),
            provides: Vec::new(),
            optional: optional.iter().map(|&other| other.to_owned()).collect(),
            reason,
        };

        Ok(PackageIndex {
            unread: UnreadRepositories::default(),
            entries: vec![
                entry("babl", Some(InstallReason::Dependency)),
                entry("gimp", Some(InstallReason::Explicit)),
                entry("inkscape", None),
                entry("leftover", Some(InstallReason::Dependency)),
            ],
            local: vec![
                node("gimp", &["babl"], InstallReason::Explicit),
                node("babl", &[], InstallReason::Dependency),
                node("leftover", &[], InstallReason::Dependency),
            ],
        })
    }

    fn details(&self, _package: &PackageName) -> Result<Option<PackageDetails>, ProbeError> {
        Ok(None)
    }
}

/// [`super::change`] as the plan that runs.
fn change(args: &PackageArgs, want: Toggle, snapshot: &Snapshot) -> Result<Plan, Refused> {
    super::change(args, want, snapshot).map(|queued| plan(&queued))
}

fn name(text: &str) -> PackageName {
    PackageName::new(text).unwrap()
}

fn search(text: Option<&str>, only: PackagesOnly) -> Vec<super::PackageRow> {
    let args = PackagesSearch {
        text: text.map(str::to_owned),
        search: None,
        only,
        aur: false,
        read: Read::default(),
    };

    found(&args, &Index).unwrap().0
}

fn names(rows: &[super::PackageRow]) -> Vec<&str> {
    rows.iter().map(|row| row.name.as_str()).collect()
}

fn args(text: &str) -> PackageArgs {
    PackageArgs {
        packages: text.split(' ').map(name).collect(),
        confirm: Confirm::default(),
    }
}

fn snapshot() -> Snapshot {
    let mut snapshot = Snapshot::default();
    snapshot.insert(InstalledPackages(BTreeSet::from([
        name("gimp"),
        name("krita"),
    ])));
    snapshot.insert(SyncPackages(BTreeSet::from([
        name("gimp"),
        name("inkscape"),
        name("krita"),
    ])));
    snapshot.insert(PackageGraph::default());
    snapshot
}

#[test]
fn a_search_looks_at_every_package_unless_told_otherwise() {
    let all = search(None, PackagesOnly::default());
    assert_eq!(names(&all), ["babl", "gimp", "inkscape", "leftover"]);

    let text = search(Some("INK"), PackagesOnly::default());
    assert_eq!(names(&text), ["inkscape"]);

    let installed = PackagesOnly {
        installed: true,
        ..PackagesOnly::default()
    };

    let installed = search(None, installed);
    assert_eq!(names(&installed), ["babl", "gimp", "leftover"]);

    let orphans = PackagesOnly {
        orphans: true,
        ..PackagesOnly::default()
    };

    let orphans = search(None, orphans);
    assert_eq!(names(&orphans), ["leftover"]);

    let optional = PackagesOnly {
        optional: true,
        ..PackagesOnly::default()
    };

    let optional = search(None, optional);
    assert_eq!(names(&optional), ["babl"], "babl is optional for gimp");
}

#[test]
fn the_listing_marks_installed_packages_and_counts_them() {
    let rows = search(None, PackagesOnly::default());
    let listing = listing(&rows);

    assert_eq!(listing.summary.as_deref(), Some("4, 3 installed"));
    assert_eq!(listing.rows[2].cells[0], "inkscape");
}

/// JSON has both versions, so the text names the newer one too.
#[test]
fn an_installed_package_with_a_newer_version_shows_both() {
    let mut rows = search(None, PackagesOnly::default());
    rows[1].version = "1.0-2".to_owned();

    let listing = listing(&rows);

    assert_eq!(listing.rows[1].cells[1], "1.0-1 -> 1.0-2");
    assert_eq!(listing.rows[0].cells[1], "1.0-1");
    assert_eq!(listing.rows[2].cells[1], "1.0-1");
}

#[test]
fn install_and_remove_plan_pacman_as_the_page_queues_it() {
    let install = change(&args("inkscape"), Toggle::On, &snapshot()).unwrap();
    assert!(matches!(
        &install.steps()[0].action,
        PlannedAction::Root(RootAction::InstallPackages { packages })
            if packages.iter().map(PackageName::as_str).eq(["inkscape"])
    ));

    let remove = change(&args("gimp"), Toggle::Off, &snapshot()).unwrap();
    assert!(matches!(
        &remove.steps()[0].action,
        PlannedAction::Root(RootAction::RemovePackages { packages: _ })
    ));
}

/// The packages of the one removal step `asked` plans.
fn removed(asked: &str) -> Vec<String> {
    let remove = change(&args(asked), Toggle::Off, &snapshot()).unwrap();

    assert_eq!(remove.steps().len(), 1);
    let PlannedAction::Root(RootAction::RemovePackages { packages }) = &remove.steps()[0].action
    else {
        panic!("not a removal: {remove:?}");
    };

    packages.iter().map(ToString::to_string).collect()
}

#[test]
fn several_packages_are_removed_in_one_step() {
    assert_eq!(removed("gimp krita"), ["gimp", "krita"]);
}

#[test]
fn a_change_the_system_has_already_is_nothing_to_do() {
    assert!(matches!(
        change(&args("gimp"), Toggle::On, &snapshot()),
        Err(Refused::NothingToDo(_))
    ));
    assert_eq!(
        change(&args("inkscape"), Toggle::Off, &snapshot()),
        Err(Refused::NothingToDo(
            "Nothing to do: `inkscape` is not installed.".to_owned()
        ))
    );
}

/// One name is named, several are counted, as cli.md says.
#[test]
fn several_packages_the_system_has_already_are_nothing_to_do_together() {
    assert_eq!(
        change(&args("gimp krita"), Toggle::On, &snapshot()),
        Err(Refused::NothingToDo(
            "Nothing to do: every package is installed already.".to_owned()
        ))
    );
}

#[test]
fn a_package_no_repository_offers_is_unknown_with_a_hint() {
    let refused = change(&args("inkscap"), Toggle::On, &snapshot());

    assert!(
        matches!(&refused, Err(Refused::Unknown(message)) if message.contains("inkscape")),
        "{refused:?}"
    );
}

#[test]
fn without_the_databases_the_change_is_unavailable() {
    for want in [Toggle::On, Toggle::Off] {
        assert!(matches!(
            change(&args("gimp"), want, &Snapshot::default()),
            Err(Refused::Unavailable(_))
        ));
    }
}

#[test]
fn a_package_row_as_json_keeps_its_name_as_a_string() {
    use super::PackageRow;

    let row = PackageRow {
        name: name("gimp"),
        description: toolbox_text::plain("Image editor"),
        version: "2.10-1".to_owned(),
        repository: Some("extra".to_owned()),
        size: 2048,
        installed: None,
    };

    assert_eq!(
        serde_json::to_string(&row).unwrap(),
        r#"{"id":"gimp","description":"Image editor","version":"2.10-1","repository":"extra","size":2048,"installed":null}"#
    );
}

#[test]
fn an_installed_package_names_its_reason_in_json() {
    use super::rows::InstalledRow;

    let row = InstalledRow {
        version: "2.10-1".to_owned(),
        reason: InstallReason::Dependency,
    };

    assert_eq!(
        serde_json::to_string(&row).unwrap(),
        r#"{"version":"2.10-1","reason":"dependency"}"#
    );
}

#[test]
fn the_facts_name_every_field() {
    let info = PackageInfo {
        name: name("gimp"),
        description: toolbox_text::plain("About gimp"),
        version: "1.0-1".to_owned(),
        repository: Some("extra".to_owned()),
        size: 2048,
        url: None,
        licenses: vec![toolbox_text::plain("GPL-3.0-or-later")],
        groups: Vec::new(),
        depends: vec!["gegl".to_owned()],
        optional: vec![
            OptionalRow {
                name: name("babl"),
                reason: Some(toolbox_text::plain("for images")),
            },
            OptionalRow {
                name: name("gutenprint"),
                reason: None,
            },
        ],
        required_by: Vec::new(),
        provides: Vec::new(),
        conflicts: Vec::new(),
        replaces: Vec::new(),
        installed: None,
    };

    let text = info_text(crate::out::paint(OutputSettings::default()), &info);

    for fact in ["extra", "2.0 KiB", "GPL-3.0-or-later", "depends on", "gegl"] {
        assert!(text.contains(fact), "{fact} in {text}");
    }

    assert!(
        text.lines()
            .any(|line| line.trim_start().starts_with("optional")
                && line.ends_with("babl: for images")),
        "{text}"
    );
    assert!(!text.contains("gutenprint:"), "{text}");

    let json = serde_json::to_string(&info.optional).unwrap();
    assert_eq!(
        json,
        r#"[{"id":"babl","reason":"for images"},{"id":"gutenprint","reason":null}]"#
    );
}

fn no_groups(_: &PackageName) -> BTreeSet<PackageName> {
    BTreeSet::new()
}

/// A name no database has is unknown on this system, as any other name is.
#[test]
fn a_package_no_database_has_is_shown_as_unavailable() {
    let args = PackageShow {
        package: name("nosuchpkg"),
        aur: false,
        read: Read::default(),
    };

    let mut out = Vec::new();
    let exit = super::show(
        &args,
        &Index,
        &no_groups,
        &mut Out::new(&mut out, OutputSettings::default()),
    );

    assert_eq!(exit, Exit::Unavailable);
}

#[test]
fn a_typo_of_a_package_hints_at_the_close_name() {
    let args = PackageShow {
        package: name("inkscap"),
        aur: false,
        read: Read::default(),
    };

    let (_, _, kept) =
        crate::testing::under_json(|out| super::show(&args, &Index, &no_groups, out));

    let said = serde_json::to_value(&kept[0]).unwrap();

    assert_eq!(said["hint"], "did you mean `inkscape`?");
}
