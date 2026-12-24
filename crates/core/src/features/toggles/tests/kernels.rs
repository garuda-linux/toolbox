//! A kernel entry, as the Setup Assistant lists them, meets the guards of
//! the Kernels page.

use toolbox_catalog::ToggleCatalog;
use toolbox_plan::Toggle;
use toolbox_state::kernels::{LinuxPackages, LocalPackage, RunningKernel};
use toolbox_state::packages::PackageGraph;
use toolbox_state::parts::InstalledPackages;

use super::super::{Refusal, Subject};
use super::toggle;
use crate::domains::Packages;
use crate::features::{RefusalText as _, Refused, kernels};
use crate::test_support::{package, packages};
use crate::{ChangeSet, Snapshot};

const KERNELS: &str = r#"
[[section]]
id = "kernels"
title = "Kernels"
icon = "x"

[[section.entry]]
id = "linux-lts"
title = "LTS kernel"
description = "L"
check = { package = "linux-lts" }
also = [{ package = "linux-lts-headers" }]
"#;

/// `linux-lts` is the only kernel and runs.
fn only_lts() -> Snapshot {
    let names = ["linux-lts", "linux-lts-headers"];
    let mut snapshot = Snapshot::default();
    snapshot.insert(LinuxPackages {
        sync: Vec::new(),
        local: names
            .iter()
            .map(|name| LocalPackage {
                name: package(name),
                version: "6.12.9-1".to_owned(),
                description: toolbox_text::plain(""),
            })
            .collect(),
    });
    snapshot.insert(InstalledPackages(packages(&names)));
    snapshot.insert(RunningKernel {
        release: toolbox_plan::KernelRelease::new("6.12.9-1-lts").unwrap(),
        package: Some(package("linux-lts")),
    });
    snapshot.insert(PackageGraph::default());
    snapshot
}

#[test]
fn the_running_kernel_entry_cannot_be_turned_off() {
    let catalog = ToggleCatalog::parse(KERNELS, "setup.toml").unwrap();
    let mut changes = ChangeSet::default();

    let refused = toggle(
        &catalog,
        "linux-lts",
        Toggle::Off,
        &only_lts(),
        &mut changes,
    );

    assert_eq!(
        refused,
        Err(Refused::new(
            Refusal::Kernel(kernels::Refusal::Running),
            Subject::Package(package("linux-lts"))
        ))
    );
    assert_eq!(changes.wish::<Packages>(&package("linux-lts")), None);
    assert_eq!(
        changes.wish::<Packages>(&package("linux-lts-headers")),
        None
    );
}

#[test]
fn a_kernel_refusal_names_the_kernel_with_the_kernels_page_code() {
    let refused = Refused::new(
        Refusal::Kernel(kernels::Refusal::LastKernel),
        Subject::Package(package("linux-lts")),
    );

    assert_eq!(refused.refusal.code(), "last-kernel");
    assert_eq!(
        refused.refusal.text_id(),
        Some("kernels-refusal-last-kernel")
    );
    assert_eq!(refused.subject, Subject::Package(package("linux-lts")));
}
