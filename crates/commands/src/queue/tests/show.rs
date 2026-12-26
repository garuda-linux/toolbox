use toolbox_cli::Exit;
use toolbox_cli::args::Read;
use toolbox_core::domains::{AurPackages, AurWish, Packages};
use toolbox_core::testing::Queue as _;
use toolbox_core::{ChangeSet, planned};
use toolbox_plan::Toggle;
use toolbox_state::Snapshot;
use toolbox_state::packages::PackageGraph;
use toolbox_state::parts::InstalledPackages;

use super::super::run::take_out;
use super::super::show::print;
use super::super::{held, restore};
use super::Kept;
use crate::out::{Out, OutputSettings};

fn shown(kept: &Kept, installed: &[&str]) -> String {
    shown_as(kept, installed, Read::default())
}

fn shown_as(kept: &Kept, installed: &[&str], read: Read) -> String {
    shown_beside(kept, installed, read, false)
}

fn shown_beside(kept: &Kept, installed: &[&str], read: Read, applied: bool) -> String {
    let mut system = Snapshot::default();
    system.insert(InstalledPackages(
        installed.iter().map(|name| name.parse().unwrap()).collect(),
    ));

    let mut written = Vec::new();
    let mut out = Out::new(&mut written, OutputSettings::default());
    assert_eq!(print(kept, &system, applied, read, &mut out), Exit::Success);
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
fn a_change_the_system_met_meanwhile_is_counted_in_a_line() {
    let text = shown(&Kept::new(&["firefox", "vlc"]), &["firefox"]);

    assert!(
        text.contains("1 queued change is not listed, the system is like that already"),
        "{text}"
    );
}

#[test]
fn a_queue_the_system_lacks_whole_counts_none_as_met() {
    let text = shown(&Kept::new(&["firefox", "vlc"]), &[]);

    assert!(!text.contains("not listed"), "{text}");
}

/// The queue of an install and the removal of a protected package, as only
/// an edited file holds it, and the system that refuses it.
pub(super) fn with_a_refused_change() -> (Kept, Snapshot) {
    let kept = Kept::new(&["firefox"]);
    let mut saved = kept.saved.borrow().clone();
    let mut pacman = ChangeSet::default();
    pacman.want::<Packages>("pacman".parse().unwrap(), Toggle::Off, &Snapshot::default());
    saved.changes.extend(pacman.to_saved().changes);
    *kept.saved.borrow_mut() = saved;

    let mut system = Snapshot::default();
    system.insert(InstalledPackages(["pacman".parse().unwrap()].into()));
    system.insert(PackageGraph::default());

    (kept, system)
}

#[test]
fn an_edit_learns_of_the_change_it_leaves_out() {
    let (kept, system) = with_a_refused_change();

    let mut told = Vec::new();
    let queue = held(&kept, &system, |note| told.push(note.to_owned())).unwrap();

    assert_eq!(queue.changes.len(), 1);
    assert_eq!(told.len(), 1);
    assert!(told[0].starts_with("left out: Remove pacman. "), "{told:?}");
    assert_eq!(kept.keys(), ["firefox", "pacman"], "the file keeps it");
}

#[test]
fn a_refused_change_leaves_the_file_with_the_apply() {
    let (kept, system) = with_a_refused_change();
    let queue = held(&kept, &system, |_| {}).unwrap();

    take_out(&kept, &queue.rejected).unwrap();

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

/// The file of a run that ended without a word, after its first change.
fn cut_off() -> Kept {
    let kept = Kept::new(&["firefox"]);
    let mut changes = restore(&kept.saved.borrow(), &Snapshot::default());
    let (_, owners) = planned(&changes);
    changes.started(&owners);
    changes.want::<Packages>("vlc".parse().unwrap(), Toggle::On, &Snapshot::default());
    *kept.saved.borrow_mut() = changes.to_saved();
    kept
}

#[test]
fn a_change_whose_run_was_cut_off_says_so_until_the_system_shows_it() {
    let text = shown(&cut_off(), &[]);

    assert!(text.contains("firefox (its run was cut off)"), "{text}");
    assert_eq!(text.matches("cut off").count(), 1, "{text}");

    let met = shown(&cut_off(), &["firefox"]);
    assert!(!met.contains("cut off"), "{met}");
    assert!(met.contains("1 queued change is not listed"), "{met}");

    let json = Read { json: true };
    let shown: serde_json::Value = serde_json::from_str(&shown_as(&cut_off(), &[], json)).unwrap();
    assert_eq!(shown["changes"][0]["cut_off"], true, "{shown}");
    assert_eq!(shown["changes"][1]["cut_off"], false, "{shown}");
}

/// The marks of a run that goes on.
#[test]
fn no_change_is_cut_off_while_the_queue_is_applied() {
    let text = shown_beside(&cut_off(), &[], Read::default(), true);

    assert!(!text.contains("cut off"), "{text}");
}
