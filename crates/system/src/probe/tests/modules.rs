use std::sync::Arc;

use toolbox_plan::KernelModule;
use toolbox_state::network::ModuleFacts;
use toolbox_state::parts::OwnBlacklist;

use super::super::FailedProbes;
use super::fakes::{FakeModules, FakePackages};
use super::{Probe, host, installed, probe_snapshot, sources};
use crate::ProbeError;

/// The app's own blacklist is a part of the snapshot, so the page lists
/// the blacklisted module once the probe has read it.
#[test]
fn the_own_module_blacklist_is_a_part_of_the_snapshot() {
    let (snapshot, issues) = probe_snapshot(&sources(FakePackages::new(Ok(installed())), host()));
    let wl = KernelModule::new("wl").unwrap();

    assert_eq!(issues, []);
    assert_eq!(
        snapshot.part::<OwnBlacklist>(),
        Some(&OwnBlacklist(core::iter::once(wl).collect()))
    );
}

/// The kernel's modules come with the snapshot too, so the guard of a
/// restored blacklist change can check it before the page is opened.
#[test]
fn the_kernel_modules_are_a_part_of_the_snapshot() {
    let (snapshot, _issues) = probe_snapshot(&sources(FakePackages::new(Ok(installed())), host()));

    assert_eq!(
        snapshot.part::<ModuleFacts>(),
        Some(&ModuleFacts::default())
    );
}

/// The page says itself that it could not read the drivers, so no issue
/// says it twice. The guard of a restored blacklist change still learns it.
#[test]
fn unread_kernel_modules_are_a_failed_probe_without_an_issue() {
    let mut sources = sources(FakePackages::new(Ok(installed())), host());
    sources.modules = Arc::new(FakeModules(Err(ProbeError::fake("modules.dep"))));

    let (snapshot, issues) = probe_snapshot(&sources);

    assert_eq!(issues, []);
    assert_eq!(snapshot.part::<ModuleFacts>(), None);
    assert_eq!(
        snapshot.part::<FailedProbes>(),
        Some(&FailedProbes::new([Probe::ModuleBlacklist]))
    );
}
