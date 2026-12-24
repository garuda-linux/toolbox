use toolbox_cli::Exit;
use toolbox_cli::args::Read;
use toolbox_core::ChangeSet;
use toolbox_core::domains::{AurPackages, AurWish, Packages};
use toolbox_core::features::Unchecked;
use toolbox_core::testing::Queue as _;
use toolbox_plan::Toggle;
use toolbox_state::Snapshot;
use toolbox_state::packages::PackageGraph;
use toolbox_state::parts::InstalledPackages;

use super::super::restore;
use super::super::run::take_out;
use super::super::show::print;
use super::Kept;
use crate::out::{Out, OutputSettings};

fn shown(kept: &Kept, installed: &[&str]) -> String {
    shown_as(kept, installed, Read::default())
}

fn shown_as(kept: &Kept, installed: &[&str], read: Read) -> String {
    let mut system = Snapshot::default();
    system.insert(InstalledPackages(
        installed.iter().map(|name| name.parse().unwrap()).collect(),
    ));

    let mut written = Vec::new();
    let mut out = Out::new(&mut written, OutputSettings::default());
    assert_eq!(print(kept, &system, read, &mut out), Exit::Success);
    drop(out);

    String::from_utf8(written).unwrap()
}

fn holding(changes: &ChangeSet) -> Kept {
    let kept = Kept::new(&[]);
    *kept.saved.borrow_mut() = changes.to_saved();
    kept
}

fn planned_part(text: &str) -> &str {
    let (_list, planned) = text.split_once("Planned").unwrap();
    planned
}

#[test]
fn a_change_the_system_met_meanwhile_is_left_out_with_a_line() {
    let text = shown(&Kept::new(&["firefox", "vlc"]), &["firefox"]);

    assert!(
        text.contains("1 queued change is left out, the system is like that already"),
        "{text}"
    );
}

#[test]
fn a_queue_the_system_lacks_whole_says_nothing_left_out() {
    let text = shown(&Kept::new(&["firefox", "vlc"]), &[]);

    assert!(!text.contains("left out"), "{text}");
}

/// The removal of a protected package, as only an edited file holds it.
#[test]
fn a_refused_change_leaves_the_file_with_the_apply() {
    let kept = Kept::new(&["firefox"]);
    let mut saved = kept.saved.borrow().clone();
    let mut pacman = ChangeSet::default();
    pacman.want::<Packages>("pacman".parse().unwrap(), Toggle::Off, &Snapshot::default());
    saved.changes.extend(pacman.to_saved().changes);
    *kept.saved.borrow_mut() = saved.clone();

    let mut system = Snapshot::default();
    system.insert(InstalledPackages(["pacman".parse().unwrap()].into()));
    system.insert(PackageGraph::default());

    let mut changes = restore(&saved, &system).unwrap();
    let rejected = Unchecked::all().recheck(&mut changes, &system);
    take_out(&kept, &rejected).unwrap();
    assert_eq!(kept.keys(), ["firefox"]);
}

#[test]
fn the_planned_part_names_the_builds_whose_steps_are_not_known_yet() {
    let system = Snapshot::default();
    let mut changes = ChangeSet::default();
    changes.want::<AurPackages>("sl-git".parse().unwrap(), AurWish::Waiting, &system);

    let text = shown(&holding(&changes), &[]);
    let planned = planned_part(&text);
    assert!(
        planned.contains(
            "The build of sl-git from the AUR comes on top. Its steps are known once the apply has read its build order."
        ),
        "{planned}"
    );

    changes.want::<AurPackages>("paru-git".parse().unwrap(), AurWish::Waiting, &system);
    changes.want::<Packages>("firefox".parse().unwrap(), Toggle::On, &system);

    let both = shown(&holding(&changes), &[]);
    let beside_it = planned_part(&both);
    assert!(beside_it.contains("firefox"), "{beside_it}");
    assert!(
        beside_it.contains(
            "The builds of paru-git, sl-git from the AUR come on top. Their steps are known once the apply has read their build orders."
        ),
        "{beside_it}"
    );
}

#[test]
fn json_names_the_builds_whose_steps_are_not_known_yet() {
    let mut changes = ChangeSet::default();
    changes.want::<AurPackages>(
        "sl-git".parse().unwrap(),
        AurWish::Waiting,
        &Snapshot::default(),
    );

    for (kept, builds) in [
        (holding(&changes), serde_json::json!(["sl-git"])),
        (Kept::new(&["firefox"]), serde_json::json!([])),
    ] {
        let read = Read { json: true };
        let shown: serde_json::Value = serde_json::from_str(&shown_as(&kept, &[], read)).unwrap();

        assert_eq!(shown["builds_without_steps"], builds);
    }
}

#[test]
fn a_queue_without_a_build_speaks_of_none() {
    let text = shown(&Kept::new(&["firefox"]), &[]);

    assert!(!text.contains("AUR"), "{text}");
}
