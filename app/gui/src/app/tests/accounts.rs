//! An account another program adds or removes reads the system again,
//! and Home's facts with it.

use core::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use tokio::runtime::Runtime;
use tokio::sync::watch;
use toolbox_services::testing::until;
use toolbox_state::Snapshot;
use toolbox_system::{Facts, ProbeError};

use super::{launch, started};
use crate::app::{Setup, SystemPorts};
use crate::apply::ApplyHandle;
use crate::home::HomeReaders;
use crate::waking::Wake;

fn unread_facts() -> Facts {
    Facts {
        packages: Err(ProbeError::Unavailable),
        kernel: Err(ProbeError::Unavailable),
        booted: Err(ProbeError::Unavailable),
        disk: Err(ProbeError::Unavailable),
        package_cache: Err(ProbeError::Unavailable),
        orphans: Err(ProbeError::Unavailable),
        database_locked: Err(ProbeError::Unavailable),
        failed_units: Err(ProbeError::Unavailable),
    }
}

#[test]
fn changed_system_files_read_the_system_again_but_not_during_a_run() {
    let runtime = Runtime::new().unwrap();
    let reads = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&reads);
    let snapshot = crate::snapshot::spawn(runtime.handle(), Wake::none(), move || {
        counted.fetch_add(1, Ordering::Relaxed);
        (Snapshot::default(), Vec::new())
    });

    let fact_reads = Arc::new(AtomicUsize::new(0));
    let counted_facts = Arc::clone(&fact_reads);
    let facts = crate::reader::spawn(runtime.handle(), Wake::none(), "facts", move || {
        counted_facts.fetch_add(1, Ordering::Relaxed);
        unread_facts()
    });

    let (accounts, system_files) = watch::channel(());
    let (reports, apply) = ApplyHandle::feeding(Wake::none());
    let mut harness = launch(Setup {
        apply: Some(apply),
        system: SystemPorts {
            snapshot: Some(snapshot),
            system_files: Some(system_files),
            ..SystemPorts::default()
        },
        home: HomeReaders {
            facts: Some(facts),
            ..HomeReaders::default()
        },
        ..Setup::default()
    });

    until("the first read never landed", || {
        harness.step();
        !harness.state().first_read() && !harness.state().services.home.awaits()
    });
    let first = reads.load(Ordering::Relaxed);
    let first_facts = fact_reads.load(Ordering::Relaxed);

    accounts.send(()).unwrap();
    until("the accounts were never read again", || {
        harness.step();
        reads.load(Ordering::Relaxed) > first && fact_reads.load(Ordering::Relaxed) > first_facts
    });

    reports.send(started());
    harness.step();
    let before = reads.load(Ordering::Relaxed);
    accounts.send(()).unwrap();
    for _ in 0..3_u8 {
        harness.step();
    }

    std::thread::sleep(core::time::Duration::from_millis(50));

    assert_eq!(reads.load(Ordering::Relaxed), before);
}
