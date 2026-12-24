//! The programs of the snapshot run beside each other.

use core::time::Duration;
use std::path::PathBuf;
use std::sync::Arc;

use parking_lot::{Condvar, Mutex};
use toolbox_state::boot::{BootLoader, CurrentGrub, KernelCmdline, Machine, PlymouthState};

use super::fakes::{FakeBoot, FakePackages, sources};
use super::{UnitOwners, host, installed};
use crate::packages::{PackageScan, PackageSource};
use crate::probe::{Sources, probe_snapshot};
use crate::units::{SystemUnitFiles, UnitSource, UserUnitFiles};
use crate::{BootSource, MergeSource, ProbeError};

const PROGRAMS: usize = 4;
const PATIENCE: Duration = Duration::from_secs(5);

/// Programs that end once all of them run.
#[derive(Default)]
struct Together {
    running: Mutex<usize>,
    started: Condvar,
}

impl Together {
    fn run<T>(&self) -> Result<T, ProbeError> {
        let mut running = self.running.lock();
        *running += 1;
        self.started.notify_all();
        let waited =
            self.started
                .wait_while_for(&mut running, |running| *running < PROGRAMS, PATIENCE);

        drop(running);

        assert!(!waited.timed_out(), "one waited for the end of another");
        Err(ProbeError::Unavailable)
    }
}

impl UnitSource for Together {
    fn system_unit_files(&self) -> Result<SystemUnitFiles, ProbeError> {
        self.run()
    }

    fn user_unit_files(&self) -> Result<UserUnitFiles, ProbeError> {
        self.run()
    }
}

impl MergeSource for Together {
    fn waiting(&self) -> Result<Vec<PathBuf>, ProbeError> {
        self.run()
    }
}

impl BootSource for Together {
    fn grub(&self) -> Result<CurrentGrub, ProbeError> {
        FakeBoot.grub()
    }

    fn plymouth(&self) -> Result<PlymouthState, ProbeError> {
        FakeBoot.plymouth()
    }

    fn virtual_machine(&self) -> Result<Machine, ProbeError> {
        self.run()
    }

    fn loader(&self) -> Result<BootLoader, ProbeError> {
        FakeBoot.loader()
    }

    fn kernel_cmdline(&self) -> Result<KernelCmdline, ProbeError> {
        FakeBoot.kernel_cmdline()
    }
}

struct PanickingOwners(FakePackages);

impl PackageSource for PanickingOwners {
    fn scan(&self) -> Box<dyn PackageScan + '_> {
        self.0.scan()
    }

    fn unit_owners(&self) -> Result<UnitOwners, ProbeError> {
        panic!("the unit owner read")
    }
}

#[test]
fn a_program_that_hangs_holds_none_of_the_others() {
    let together = Arc::new(Together::default());
    let sources = Sources {
        units: Arc::<Together>::clone(&together),
        boot: Arc::<Together>::clone(&together),
        merges: together,
        ..sources(FakePackages::new(Ok(installed())), host())
    };

    let (_snapshot, issues) = probe_snapshot(&sources);

    assert!(
        issues
            .iter()
            .all(|issue| issue.error == ProbeError::Unavailable),
        "{issues:?}"
    );
}

#[test]
#[should_panic(expected = "the unit owner read")]
fn a_panic_of_the_unit_owner_read_is_passed_on() {
    let packages = FakePackages::new(Ok(installed()));

    probe_snapshot(&Sources {
        packages: Arc::new(PanickingOwners(packages.clone())),
        ..sources(packages, host())
    });
}
