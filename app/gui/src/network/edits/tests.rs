use std::collections::BTreeSet;

use toolbox_core::ChangeSet;
use toolbox_core::features::network::{HOTSPOT_PACKAGE, Refusal, plan_unload};
use toolbox_core::features::packages::queue::Refusal as PackageRefusal;
use toolbox_plan::{KernelModule, UnitScope};
use toolbox_state::Snapshot;
use toolbox_state::parts::{InstalledPackages, SyncPackages};

use crate::command::{AppCommand, DriverAction, NetworkCommand, ServiceCommand};
use crate::network::{Address, Network};
use crate::page::PageId;
use crate::page_service::{Answer, Owner, PageService as _, PlanOwner as _, Run};
use crate::refused::Refused;

#[test]
fn a_blacklist_click_before_the_drivers_are_read_is_refused() {
    let mut network = Network::default();
    let command = AppCommand::Network(NetworkCommand::Blacklist {
        module: KernelModule::new("r8169").unwrap(),
        on: toolbox_plan::Toggle::On,
    });

    let handled = network.handle(&command, &ChangeSet::default(), &Snapshot::default());

    assert!(handled.queued().is_none());
    let refused = network.refusal().unwrap();
    assert_eq!(refused.refusal, Refusal::Unavailable);
    assert_eq!(refused.subject, "r8169");
}

/// The hotspot tool meets the package rules, as pciutils does.
#[test]
fn a_hotspot_no_repository_offers_is_refused() {
    let mut network = Network::default();
    let mut snapshot = Snapshot::default();

    snapshot.insert(InstalledPackages(BTreeSet::new()));
    snapshot.insert(SyncPackages(BTreeSet::new()));
    let command = AppCommand::Network(NetworkCommand::ToggleHotspot {
        wish: toolbox_plan::Toggle::On,
    });

    let handled = network.handle(&command, &ChangeSet::default(), &snapshot);

    assert!(handled.queued().is_none());
    let refused = network.refusal().unwrap();
    assert_eq!(
        refused.refusal,
        Refusal::Package(PackageRefusal::NotOffered)
    );
    assert_eq!(refused.subject, HOTSPOT_PACKAGE.as_str());
}

#[test]
fn dismissing_takes_only_the_network_refusal_away() {
    let mut network = Network::default();
    network.set_refusal(Some(Refused::new(Refusal::Unavailable, "r8169".to_owned())));

    let other = network.receive(
        &AppCommand::DismissRefusal(PageId::Packages),
        &ChangeSet::default(),
        &Snapshot::default(),
    );

    assert!(!other.is_taken());
    assert!(network.refusal().is_some());

    let handled = network.receive(
        &AppCommand::DismissRefusal(PageId::Network),
        &ChangeSet::default(),
        &Snapshot::default(),
    );

    assert!(handled.is_taken());
    assert!(network.refusal().is_none());
}

/// The page lists the system's units too, which App reads in.
#[test]
fn refresh_asks_for_the_system_and_its_units() {
    let mut network = Network::default();

    let handled = network.handle(
        &AppCommand::Network(NetworkCommand::Refresh),
        &ChangeSet::default(),
        &Snapshot::default(),
    );

    assert!(handled.is_taken());
    assert_eq!(
        handled.asked(),
        [
            AppCommand::ReadSystem,
            AppCommand::Service(ServiceCommand::Refresh(UnitScope::System)),
        ]
    );
}

#[test]
fn the_address_clicks_are_the_services() {
    let mut network = Network::default();

    for command in [NetworkCommand::LookupAddress, NetworkCommand::ForgetAddress] {
        let handled = network.handle(
            &AppCommand::Network(command),
            &ChangeSet::default(),
            &Snapshot::default(),
        );

        assert!(handled.is_taken());
        assert_eq!(handled.asked(), []);
    }

    assert_eq!(network.address(), &Address::NotAsked);
}

#[test]
fn a_refused_driver_load_names_the_driver() {
    let mut network = Network::default();
    let r8169 = KernelModule::new("r8169").unwrap();

    let handled = network.handle(
        &AppCommand::Network(NetworkCommand::LoadDriver {
            module: r8169.clone(),
            action: DriverAction::Unload,
        }),
        &ChangeSet::default(),
        &Snapshot::default(),
    );

    let run = Run::in_console(plan_unload(&r8169), Owner::Network);
    assert_eq!(handled.asked(), [AppCommand::Answer(Answer::Run(run))]);
    assert_eq!(network.refusal(), None);

    network.plan_refused();

    let busy = Refused::new(Refusal::Busy, "r8169".to_owned());
    assert_eq!(network.refusal(), Some(&busy));
}
