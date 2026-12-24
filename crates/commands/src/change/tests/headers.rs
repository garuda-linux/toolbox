use toolbox_cli::Exit;
use toolbox_core::features::kernels::kernels_of;
use toolbox_plan::PackageName;
use toolbox_state::kernels::LinuxPackages;

use super::super::{KernelChange, kernel};
use super::kernel_system;

fn headers_of(name: &str, snapshot: &toolbox_state::Snapshot) -> (Exit, String) {
    let (kernels, _) = kernels_of(snapshot).unwrap();
    let name = PackageName::new(name).unwrap();
    let (planned, _) = kernel(&kernels, &name, KernelChange::Headers, snapshot, || None);
    let refused = planned.unwrap_err();

    (refused.exit(), refused.message().to_owned())
}

/// As `kernels default` of it.
#[test]
fn headers_of_a_kernel_that_is_not_installed_are_unknown() {
    let (exit, message) = headers_of("linux-zen", &kernel_system("0"));

    assert_eq!(exit, Exit::Unavailable);
    assert!(message.contains("linux-zen is not installed"), "{message}");
}

/// `linux` is 6.14.0-3, the repository has 6.14.0-4 and so would its
/// headers. The capture of the system has the headers taken out.
#[test]
fn headers_of_an_outdated_kernel_wait_for_the_update() {
    let mut snapshot = kernel_system("0");
    let mut packages = snapshot.part::<LinuxPackages>().unwrap().clone();
    packages
        .local
        .retain(|package| package.name.as_str() != "linux-headers");
    snapshot.insert(packages);

    let (exit, message) = headers_of("linux", &snapshot);

    assert_eq!(exit, Exit::PageRule);
    assert!(message.contains("update first"), "{message}");
}

/// As `linux-garuda-eac`, with no `linux-headers` anywhere.
#[test]
fn headers_no_repository_offers_are_refused() {
    let mut snapshot = kernel_system("0");
    let mut packages = snapshot.part::<LinuxPackages>().unwrap().clone();
    packages
        .local
        .retain(|package| package.name.as_str() != "linux-headers");
    packages
        .sync
        .retain(|package| package.name.as_str() != "linux-headers");
    snapshot.insert(packages);

    let (exit, message) = headers_of("linux", &snapshot);

    assert_eq!(exit, Exit::PageRule);
    assert!(message.contains("no repository offers"), "{message}");
}
