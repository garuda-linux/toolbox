use core::sync::atomic::{AtomicUsize, Ordering};
use core::time::Duration;
use std::sync::Arc;

use tokio::runtime::Runtime;
use toolbox_core::ChangeSet;
use toolbox_core::features::PlanEnd;
use toolbox_core::features::bootrepair::Refusal;
use toolbox_core::features::bootrepair::page::{Booted, Facts, Offer, Progress};
use toolbox_plan::{RepairRoot, Toggle, VolumeDevice};
use toolbox_state::Snapshot;
use toolbox_state::bootrepair::RepairFacts;
use toolbox_system::{DryRunRepair, ProbeError, RepairSource};

use super::{BootRepair, BootRepairSetup};
use crate::command::{AppCommand, BootRepairCommand};
use crate::page::PageId;
use crate::page_service::{Answer, PageService as _, PlanOwner as _};
use crate::testing::until;

#[derive(Default)]
struct Counted(AtomicUsize);

impl RepairSource for Counted {
    fn facts(&self) -> Result<RepairFacts, ProbeError> {
        self.0.fetch_add(1, Ordering::SeqCst);
        DryRunRepair.facts()
    }
}

fn repair(forced: Toggle) -> (Runtime, Arc<Counted>, BootRepair) {
    let runtime = Runtime::new().unwrap();
    let source = Arc::new(Counted::default());
    let setup = BootRepairSetup {
        runtime: runtime.handle().clone(),
        source: Arc::<Counted>::clone(&source),
        forced,
    };

    let repair = BootRepair::new(Some(setup), egui::Context::default());
    (runtime, source, repair)
}

fn booted(live: bool) -> Snapshot {
    let mut snapshot = Snapshot::default();
    snapshot.insert(toolbox_system::Host {
        user: None,
        live_iso: live,
        desktops: Vec::new(),
        edition: None,
        reboot_pending: false,
    });

    snapshot
}

/// Home is in view, so nothing opens the page.
fn settle(repair: &mut BootRepair, live: bool) {
    until("the disks were never read", || {
        repair.take(PageId::Home, &booted(live));
        matches!(repair.facts(), Facts::Known(_))
    });
}

fn handle(repair: &mut BootRepair, command: BootRepairCommand) -> bool {
    repair
        .handle(
            &AppCommand::BootRepair(command),
            &ChangeSet::default(),
            &Snapshot::default(),
        )
        .is_taken()
}

fn offers(answers: &[AppCommand]) -> Vec<bool> {
    answers
        .iter()
        .filter_map(|answer| {
            if let AppCommand::Answer(Answer::OfferBootRepair(offered)) = answer {
                Some(*offered)
            } else {
                None
            }
        })
        .collect()
}

#[test]
fn an_installed_system_hides_the_page_and_reads_nothing() {
    let (_runtime, source, mut repair) = repair(Toggle::Off);

    repair.open();
    std::thread::sleep(Duration::from_millis(50));
    repair.take(PageId::Home, &booted(false));

    assert!(!repair.offered());
    assert_eq!(*repair.facts(), Facts::NotAsked);
    assert_eq!(source.0.load(Ordering::SeqCst), 0);
}

#[test]
fn the_live_iso_offers_the_page_and_reads_once() {
    let (_runtime, source, mut repair) = repair(Toggle::Off);

    repair.see_live(Booted::Live);
    assert_eq!(repair.offer(), Offer::Live);

    repair.open();
    settle(&mut repair, true);
    repair.open();

    assert!(matches!(repair.facts(), Facts::Known(_)));
    assert_eq!(source.0.load(Ordering::SeqCst), 1);
}

#[test]
fn the_flag_shows_the_test_mode_and_a_run_reads_again_after_it_ended() {
    let (_runtime, source, mut repair) = repair(Toggle::On);

    assert_eq!(repair.offer(), Offer::Test);
    repair.open();
    settle(&mut repair, false);

    repair.started();
    repair.plan_started();
    repair.plan_finished(PlanEnd::Failed);

    assert_eq!(repair.progress(), Progress::Failed);
    until("the disks were never read again", || {
        source.0.load(Ordering::SeqCst) >= 2
    });

    assert_eq!(source.0.load(Ordering::SeqCst), 2);
    repair.forget();
    assert_eq!(repair.progress(), Progress::None);
}

#[test]
fn the_sidebar_hears_of_the_boot_repair_offer_only_when_it_changes() {
    let mut repair = BootRepair::default();
    let live = booted(true);

    assert_eq!(offers(&repair.take(PageId::Home, &live)), [true]);
    assert_eq!(offers(&repair.take(PageId::Home, &live)), [false; 0]);
    assert_eq!(
        offers(&repair.take(PageId::Home, &Snapshot::default())),
        [false]
    );
}

#[test]
fn forget_is_the_services_and_a_refusal_goes_when_dismissed() {
    let mut repair = BootRepair::default();
    repair.set_refusal(Some(Refusal::NotOffered));

    assert!(handle(&mut repair, BootRepairCommand::Forget));
    assert!(repair.refusal().is_some());

    let dismissed = repair.receive(
        &AppCommand::DismissRefusal(PageId::BootRepair),
        &ChangeSet::default(),
        &Snapshot::default(),
    );

    assert!(dismissed.is_taken());
    assert!(repair.refusal().is_none());
}

/// Without facts there is nothing to build a plan from.
#[test]
fn a_repair_before_the_disks_are_read_is_refused() {
    let command = || BootRepairCommand::Repair {
        system: RepairRoot::Open {
            device: VolumeDevice::new("/dev/sda2").unwrap(),
        },
        layout: None,
        passphrase: None,
        target: None,
    };

    let mut hidden = BootRepair::default();
    let mut unread = BootRepair::showing(Offer::Live, Facts::NotAsked, Progress::None);

    assert!(handle(&mut hidden, command()));
    assert!(handle(&mut unread, command()));

    let why = |repair: &BootRepair| repair.refusal().map(|refused| refused.refusal);
    assert_eq!(why(&hidden), Some(Refusal::NotOffered));
    assert_eq!(why(&unread), Some(Refusal::Unavailable));
    assert_eq!(unread.progress(), Progress::None);
}
