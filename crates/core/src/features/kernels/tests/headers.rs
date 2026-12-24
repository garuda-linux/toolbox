//! The headers a kernel needs, queued for the kernels that lack them.

use std::collections::BTreeMap;

use toolbox_plan::Toggle;

use super::super::{
    HeadersRefusal, Kernel, KernelReleases, LinuxPackages, build_release, headers_refusal,
    install_missing_headers, kernels, lacks_headers, toggle,
};
use super::{local, named, repository, sample, wish, zen_runs};
use crate::ChangeSet;
use crate::test_support::package;
use crate::testing::features::kernels::{release, repo};

/// `linux-garuda-eac`, offered without headers.
fn without_headers() -> Kernel {
    let packages = LinuxPackages {
        sync: vec![repo("garuda", "linux-garuda-eac", "7.3.8-2")],
        local: vec![local("linux-garuda-eac", "7.3.8-2")],
    };

    let releases = KernelReleases(BTreeMap::from([(
        package("linux-garuda-eac"),
        release("7.3.8-2-garuda-eac"),
    )]));

    kernels(&packages, &releases).remove(0)
}

#[test]
fn a_kernel_whose_headers_no_repository_offers_lacks_none() {
    let kernel = without_headers();

    assert_eq!(headers_refusal(&kernel), Some(HeadersRefusal::Unavailable));
    assert!(!lacks_headers(&kernel, &ChangeSet::default()));
}

#[test]
fn an_installed_kernel_without_headers_keeps_its_repository() {
    let kernel = without_headers();

    assert_eq!(kernel.origin, repository("garuda"));
    assert_eq!(kernel.version, "7.3.8-2");
}

/// As a kernel from the AUR with its headers.
#[test]
fn headers_installed_from_outside_the_repositories_are_not_refused() {
    let kernel = Kernel {
        headers_installed: true,
        ..without_headers()
    };

    assert_eq!(headers_refusal(&kernel), None);
}

#[test]
fn missing_headers_are_queued_for_every_installed_kernel_that_lacks_them() {
    let (kernels, snapshot) = sample();
    let mut changes = ChangeSet::default();

    assert!(!lacks_headers(named(&kernels, "linux"), &changes));
    assert!(lacks_headers(named(&kernels, "linux-lts"), &changes));
    assert!(!lacks_headers(named(&kernels, "linux-zen"), &changes));

    install_missing_headers(&kernels, &mut changes, &snapshot);

    assert_eq!(wish(&changes, "linux-lts-headers"), Some(Toggle::On));
    assert_eq!(changes.len(), 1);
    assert!(!lacks_headers(named(&kernels, "linux-lts"), &changes));
}

#[test]
fn a_kernel_queued_for_removal_needs_no_headers() {
    let (kernels, snapshot) = sample();
    let lts = named(&kernels, "linux-lts");
    let mut changes = ChangeSet::default();

    toggle(
        lts,
        Toggle::Off,
        zen_runs(&kernels),
        &mut changes,
        &snapshot,
    )
    .unwrap();

    install_missing_headers(&kernels, &mut changes, &snapshot);

    assert!(!lacks_headers(lts, &changes));
    assert_eq!(wish(&changes, "linux-lts-headers"), None);
}

/// A partial upgrade: the repository has 7.3.8, the kernel is 7.3.7. Its
/// headers would come in 7.3.8, which dkms cannot build against.
fn outdated(headers: Option<&str>) -> Kernel {
    let mut installed = vec![local("linux", "7.3.7.arch1-1")];
    installed.extend(headers.map(|version| local("linux-headers", version)));

    let packages = LinuxPackages {
        sync: vec![
            repo("core", "linux", "7.3.8.arch1-1"),
            repo("core", "linux-headers", "7.3.8.arch1-1"),
        ],
        local: installed,
    };

    kernels(&packages, &KernelReleases::default()).remove(0)
}

#[test]
fn headers_of_another_version_than_the_kernel_count_as_missing() {
    let kernel = outdated(Some("7.3.8.arch1-1"));

    assert!(!kernel.headers_installed);
    assert!(build_release(&kernel, &KernelReleases::default()).is_none());
}

#[test]
fn an_outdated_kernel_gets_no_headers_until_it_is_updated() {
    let changes = ChangeSet::default();

    for kernel in [outdated(None), outdated(Some("7.3.8.arch1-1"))] {
        assert_eq!(headers_refusal(&kernel), Some(HeadersRefusal::Outdated));
        assert!(!lacks_headers(&kernel, &changes));
    }

    let (kernels, _) = sample();
    assert_eq!(headers_refusal(named(&kernels, "linux-lts")), None);
    assert_eq!(
        headers_refusal(named(&kernels, "linux-zen")),
        Some(HeadersRefusal::NotInstalled)
    );
}
