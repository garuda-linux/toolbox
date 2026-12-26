//! Both runners take their notes from [`Notes::of`]: the direct command
//! with an empty queue before the change, `queue add` with the window's.

mod typed;

use toolbox_cli::Exit;
use toolbox_core::ChangeSet;
use toolbox_plan::testing::grub::LIMA_GRUB_CFG;
use toolbox_plan::{GrubMenu, GrubPlatform, Toggle};
use toolbox_services::catalogs::Catalogs;
use toolbox_state::Snapshot;
use toolbox_state::boot::BootLoader;
use toolbox_state::packages::PackageGraph;
use toolbox_state::parts::{InstalledPackages, SyncPackages};

use super::Notes;
use crate::change::Refused;
use crate::packages::change_onto;
use crate::queue::{Sources, build, queueable};
use crate::testing::{FakeSystem, NoAur, command, kernel_system};

const LTS_ENTRY: &str = "gnulinux-advanced-cd2fff21-4bb7-40f3-a158-406f545e11e6>gnulinux-linux-lts-advanced-cd2fff21-4bb7-40f3-a158-406f545e11e6";
const GRUB_NOTE: &str =
    "GRUB_DEFAULT names the entry of linux-lts, GRUB will start the first entry after the removal";

fn lima() -> FakeSystem {
    FakeSystem {
        grub: Some(GrubMenu::for_platform(LIMA_GRUB_CFG, GrubPlatform::Efi)),
        ..FakeSystem::default()
    }
}

/// The notes of the change in `words` behind the queue `before`.
fn notes_of(words: &str, before: &ChangeSet, snapshot: &Snapshot) -> Vec<String> {
    notes_on(words, before, snapshot, &lima())
}

fn notes_on(
    words: &str,
    before: &ChangeSet,
    snapshot: &Snapshot,
    system: &FakeSystem,
) -> Vec<String> {
    let command = command(&words.split(' ').collect::<Vec<_>>());
    let change = queueable(&command).unwrap();
    let mut after = before.clone();
    let sources = Sources {
        catalogs: &Catalogs::default(),
        system,
        aur: &NoAur,
    };

    build(&change, &sources, snapshot, &mut after).unwrap();

    Notes::new(snapshot, system).of(&change, before, &after)
}

#[test]
fn every_removal_of_the_kernel_grub_default_names_says_so() {
    let snapshot = kernel_system(LTS_ENTRY);

    for words in ["kernels remove linux-lts", "packages remove linux-lts"] {
        let notes = notes_of(words, &ChangeSet::default(), &snapshot);

        assert_eq!(notes, [GRUB_NOTE], "{words}");
    }

    let shipped = kernel_system("0");
    let notes = notes_of("kernels remove linux-lts", &ChangeSet::default(), &shipped);
    assert_eq!(notes, [""; 0]);
}

/// The change that queued the removal said it already.
#[test]
fn a_kernel_that_leaves_already_is_not_named_again() {
    let mut snapshot = kernel_system(LTS_ENTRY);
    snapshot.insert(SyncPackages(["linux-zen".parse().unwrap()].into()));
    let mut before = ChangeSet::default();
    let lts = ["linux-lts".parse().unwrap()];
    change_onto(&lts, Toggle::Off, &snapshot, &mut before).unwrap();

    let notes = notes_of("packages install linux-zen", &before, &snapshot);

    assert_eq!(notes, [""; 0]);
}

#[test]
fn systemd_boot_has_no_grub_default_to_name() {
    let mut snapshot = kernel_system(LTS_ENTRY);
    snapshot.insert(BootLoader::SystemdBoot);

    let notes = notes_of("kernels remove linux-lts", &ChangeSet::default(), &snapshot);

    assert_eq!(notes, [""; 0]);
}

#[test]
fn a_package_that_is_as_asked_already_is_named_as_left_out() {
    let mut snapshot = Snapshot::default();
    snapshot.insert(SyncPackages(["inkscape".parse().unwrap()].into()));
    snapshot.insert(PackageGraph::default());
    snapshot.insert(InstalledPackages(["gimp".parse().unwrap()].into()));
    let none = ChangeSet::default();

    assert_eq!(
        notes_of("packages remove inkscape gimp", &none, &snapshot),
        ["`inkscape` is not installed, it is left out"]
    );
}

/// Reading it may ask for the password.
#[test]
fn only_a_kernel_that_leaves_reads_the_boot_menu() {
    let mut snapshot = kernel_system(LTS_ENTRY);
    snapshot.insert(SyncPackages(["linux-zen".parse().unwrap()].into()));
    let none = ChangeSet::default();

    for (words, reads) in [
        ("packages install linux-zen", 0),
        ("kernels remove linux-lts", 1),
    ] {
        let system = lima();
        notes_on(words, &none, &snapshot, &system);

        assert_eq!(system.grub_reads.get(), reads, "{words}");
    }
}

/// The command is there to be pasted into a shell.
#[test]
fn the_command_that_removes_a_link_is_quoted_for_a_shell() {
    let linked = FakeSystem {
        links: vec![
            "/home/o'brien/.config/systemd/user/default.target.wants/my app.service".into(),
        ],
        ..FakeSystem::default()
    };

    let command = command(&["services", "disable", "sshd.service", "--user"]);
    let refused = Notes::new(&Snapshot::default(), &linked).refused(
        &queueable(&command).unwrap(),
        Refused::nothing("sshd.service does not start at login"),
    );

    assert!(
        refused.message().ends_with(
            r"remove it with: rm '/home/o'\''brien/.config/systemd/user/default.target.wants/my app.service'"
        ),
        "{}",
        refused.message()
    );
}

/// systemd lists no unit whose file is gone, so it reads as switched off.
#[test]
fn a_link_left_by_a_deleted_unit_file_is_named_in_place_of_nothing_to_do() {
    let link = "/home/ada/.config/systemd/user/default.target.wants/sshd.service";
    let linked = FakeSystem {
        links: vec![link.into()],
        ..FakeSystem::default()
    };

    let said = |change: &str, refused: &Refused, system: &FakeSystem| {
        let command = command(&["services", change, "sshd.service", "--user"]);
        Notes::new(&Snapshot::default(), system)
            .refused(&queueable(&command).unwrap(), refused.clone())
    };

    let nothing = Refused::nothing("sshd.service does not start at login");
    let named = said("disable", &nothing, &linked);
    assert_eq!(named.exit(), Exit::PageRule);
    assert_eq!(
        named.message(),
        format!(
            "sshd.service has no unit file any more, but the link that started it at login is still there\nremove it with: rm {link}"
        )
    );

    let masked = Refused::Rule("sshd.service is masked".to_owned());
    for (change, refused, system) in [
        ("disable", &nothing, &FakeSystem::default()),
        ("enable", &nothing, &linked),
        ("disable", &masked, &linked),
    ] {
        assert_eq!(said(change, refused, system), *refused, "{change}");
    }
}
