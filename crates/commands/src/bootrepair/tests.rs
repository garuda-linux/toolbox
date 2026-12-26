use serde_json::Value;
use toolbox_cli::Exit;
use toolbox_cli::args::{Confirm, RepairArgs};
use toolbox_plan::{
    PartitionDevice, Plan, PlannedAction, RepairRoot, RootAction, RootLayout, VolumeDevice,
};
use toolbox_state::bootrepair::{Encryption, Firmware, RepairFacts, parse_lsblk};

use super::{pick_target, repair};
use crate::change::Refused;
use crate::testing::without_terminal;

/// A bare-metal laptop: the running system on `nvme0n1` in LUKS, a free second
/// Garuda on `nvme1n1p2`.
const BARE_METAL: &str = toolbox_state::testing::features::bootrepair::BARE_METAL_JSON;

fn facts_of(listing: &str) -> RepairFacts {
    RepairFacts {
        firmware: Firmware::Uefi,
        missing: Vec::new(),
        inventory: parse_lsblk(listing).unwrap(),
    }
}

fn facts() -> RepairFacts {
    facts_of(BARE_METAL)
}

/// [`BARE_METAL`] edited: the mapped child of the LUKS partition
/// `nvme0n1p1` cut, so it is locked, as on the live ISO.
fn locked_laptop() -> RepairFacts {
    let mut listing: Value = serde_json::from_str(BARE_METAL).unwrap();

    listing
        .pointer_mut("/blockdevices/3/children/0")
        .and_then(Value::as_object_mut)
        .unwrap()
        .remove("children");

    facts_of(&listing.to_string())
}

fn args(system: &str) -> RepairArgs {
    RepairArgs {
        system: system.to_owned(),
        passphrase_stdin: false,
        boot_repair: true,
        trust_disk: false,
        layout: None,
        confirm: Confirm::default(),
    }
}

#[test]
fn an_unknown_system_is_not_available() {
    let refused = repair(&facts(), &args("/dev/nope"), None, &mut without_terminal()).unwrap_err();

    assert_eq!(refused.exit(), Exit::Unavailable);
    assert!(
        refused.message().contains("bootrepair show"),
        "{}",
        refused.message()
    );
}

#[test]
fn a_locked_system_without_its_passphrase_is_refused() {
    let facts = locked_laptop();
    let root = RepairRoot::Locked {
        partition: PartitionDevice::new("/dev/nvme0n1p1").unwrap(),
    };

    let locked = facts.inventory.system(&root).unwrap();

    assert_eq!(locked.encryption, Encryption::Locked);

    let refused = repair(
        &facts,
        &args(locked.device()),
        None,
        &mut without_terminal(),
    )
    .unwrap_err();

    assert!(
        refused.message().contains("no passphrase"),
        "{}",
        refused.message()
    );
}

#[test]
fn an_open_system_gets_a_regenerate_plan() {
    let plan = repair(
        &facts(),
        &args("/dev/nvme1n1p2"),
        None,
        &mut without_terminal(),
    )
    .unwrap();

    assert_ne!(plan.steps().len(), 0);
}

#[test]
fn a_target_that_is_not_listed_is_refused() {
    let refused = pick_target(&facts(), "/dev/nvme1n1p2", Some("/dev/nope")).unwrap_err();

    assert_eq!(refused.exit(), Exit::Unavailable);
}

/// The device is a plain string in JSON, also when no volume device fits it.
#[test]
fn a_system_row_as_json_keeps_its_device_as_a_string() {
    use super::SystemRow;

    let fits = SystemRow {
        device: Ok(VolumeDevice::new("/dev/sda2").unwrap()),
        label: Some(toolbox_text::plain("Garuda Linux")),
        encryption: "none",
        in_use: true,
    };

    let outside = SystemRow {
        device: Err(toolbox_text::plain("/dev/a b")),
        label: None,
        encryption: "luks",
        in_use: false,
    };

    assert_eq!(
        serde_json::to_string(&fits).unwrap(),
        r#"{"id":"/dev/sda2","name":"Garuda Linux","encryption":"none","in_use":true}"#
    );
    assert_eq!(
        serde_json::to_string(&outside).unwrap(),
        r#"{"id":"/dev/a b","name":null,"encryption":"luks","in_use":false}"#
    );
}

#[test]
fn the_systems_list_counts_the_ones_in_use() {
    use super::{SystemRow, system_listing};

    let row = |device: &str, in_use| SystemRow {
        device: Ok(VolumeDevice::new(device).unwrap()),
        label: Some(toolbox_text::plain("Garuda Linux")),
        encryption: "none",
        in_use,
    };

    let rows = [row("/dev/sda2", true), row("/dev/sdb2", false)];
    let listing = system_listing(&rows);
    assert_eq!(listing.summary.as_deref(), Some("2, 1 in use"));
    assert_eq!(listing.head, ["DEVICE", "LABEL", "STATE"]);
    assert_eq!(
        listing.hint.as_deref(),
        Some("garuda-toolbox bootrepair regenerate <device>")
    );

    assert_eq!(
        system_listing(&[row("/dev/sda2", true)]).hint.as_deref(),
        Some("garuda-toolbox bootrepair regenerate <device>"),
        "the hint names the command even when every system is in use"
    );
}

#[test]
fn a_system_the_running_system_uses_says_why_in_english() {
    let refused = repair(
        &facts(),
        &args("/dev/mapper/garuda"),
        None,
        &mut without_terminal(),
    )
    .unwrap_err();

    assert_eq!(refused.exit(), Exit::PageRule);
    assert_eq!(
        refused.message(),
        "the running system uses this disk, so nothing is written to it"
    );
}

/// Outside the live ISO the chosen disk's own programs run as root, so the
/// command line asks for the user's word first.
#[test]
fn an_installed_system_needs_trust_in_the_disk() {
    let trusted = RepairArgs {
        trust_disk: true,
        ..args("/dev/sda2")
    };

    assert_eq!(super::offered(true, &args("/dev/sda2")).ok(), Some(()));
    assert_eq!(super::offered(false, &trusted).ok(), Some(()));

    let refused = super::offered(false, &args("/dev/sda2")).unwrap_err();
    let Refused::Rule(words) = refused else {
        panic!("{refused:?}");
    };

    assert!(words.contains("--trust-disk"), "{words}");
}

fn layout_of(plan: &Plan) -> RootLayout {
    match &plan.steps()[0].action {
        PlannedAction::Root(RootAction::RepairBoot {
            system,
            work: _,
            passphrase: _,
        }) => system.layout,
        other @ (PlannedAction::Root(_) | PlannedAction::User(_)) => panic!("no repair: {other:?}"),
    }
}

/// The btrfs system of the capture repairs in Garuda's `@`, unless
/// `--layout` says it lies at the top.
#[test]
fn the_layout_given_reaches_the_repair() {
    let plain = RepairArgs {
        layout: Some(RootLayout::Plain),
        ..args("/dev/nvme1n1p2")
    };

    let usual = repair(
        &facts(),
        &args("/dev/nvme1n1p2"),
        None,
        &mut without_terminal(),
    )
    .unwrap();

    let chosen = repair(&facts(), &plain, None, &mut without_terminal()).unwrap();

    assert_eq!(layout_of(&usual), RootLayout::Subvolume);
    assert_eq!(layout_of(&chosen), RootLayout::Plain);
}

/// `--boot-repair` before the command opens the window, so the hint shows
/// the place where the command takes it.
#[test]
fn the_hint_for_an_installed_system_shows_the_working_form() {
    let hidden = RepairArgs {
        boot_repair: false,
        ..args("/dev/sda2")
    };

    let Refused::Rule(words) = super::offered(false, &hidden).unwrap_err() else {
        panic!("not a page rule");
    };

    assert_eq!(
        words,
        "Boot Repair runs on the live ISO\n\
         to test it here, put --boot-repair after the command, as in \
         `garuda-toolbox bootrepair regenerate /dev/sda2 --boot-repair --trust-disk`"
    );
}
