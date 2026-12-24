mod boot;
mod headers;
mod makes_room;
mod masks;
mod nothing;
mod offered;
mod rivals;

use toolbox_catalog::ToggleCatalog;
use toolbox_cli::Exit;
use toolbox_cli::args::UnitChange;
use toolbox_core::features::kernels::kernels_of;
use toolbox_plan::{
    GrubMenu, GrubPlatform, PackageName, PlannedAction, RootAction, Toggle, UnitName,
    UnitOperation, UnitScope,
};
use toolbox_state::Snapshot;
use toolbox_state::parts::{EnabledUnits, InstalledPackages};
use toolbox_state::services::{ActiveState, Reload, UnitMask};

use super::{
    FoundUnit, KernelChange, Refused, Switches, UnitLookup, kernel, service, task, toggle,
    typed_task,
};

pub(super) const SWITCHES: &str = r#"
[[section]]
id = "performance"
title = "Performance"
icon = "x"

[[section.entry]]
id = "ananicy-cpp"
title = "Ananicy Cpp"
description = "A"
check = { package = "ananicy-cpp" }

[[section.entry]]
id = "enable-ananicy-cpp"
title = "Enable Ananicy Cpp"
description = "E"
check = { service = "ananicy-cpp.service" }
requires = { all = ["ananicy-cpp"] }

[[section.entry]]
id = "irqbalance"
title = "irqbalance"
description = "I"
check = { package = "irqbalance" }

[[section.entry]]
id = "either"
title = "Either"
description = "One of both."
check = { package = "either" }
requires = { any = ["ananicy-cpp", "irqbalance"] }
"#;

pub(super) const fn shown<'a>(catalogs: &'a [&'a ToggleCatalog]) -> Switches<'a> {
    Switches {
        catalogs,
        desktops: &[],
    }
}

/// The page keeps such a switch at rest, so it is a page rule, and the
/// message names what to turn on first.
#[test]
fn a_switch_whose_requirement_is_off_names_the_switch_it_needs() {
    let catalog = ToggleCatalog::parse(SWITCHES, "settings.toml").unwrap();
    let mut system = Snapshot::default();
    system.insert(InstalledPackages::default());
    system.insert(EnabledUnits::default());

    let all = toggle(
        shown(&[&catalog]),
        "enable-ananicy-cpp",
        Toggle::On,
        &system,
    )
    .unwrap_err();

    let any = toggle(shown(&[&catalog]), "either", Toggle::On, &system).unwrap_err();

    assert_eq!(all.exit(), Exit::PageRule);
    assert_eq!(
        all.message(),
        "this switch needs `ananicy-cpp` turned on first"
    );
    assert_eq!(any.exit(), Exit::PageRule);
    assert_eq!(
        any.message(),
        "this switch needs `ananicy-cpp` or `irqbalance` turned on first"
    );
}

pub(super) fn unit() -> UnitName {
    UnitName::new("sshd.service").unwrap()
}

pub(super) const fn found(active: ActiveState) -> UnitLookup {
    UnitLookup::Found(FoundUnit {
        active,
        mask: UnitMask::Off,
        own_file: false,
        reload: Reload::Unknown,
        no_boot_switch: None,
    })
}

/// The page greys both out, so neither plans a step that fails.
#[test]
fn a_masked_unit_does_not_start_and_a_stopped_one_does_not_reload() {
    let masked = UnitLookup::Found(FoundUnit {
        active: ActiveState::Inactive,
        mask: UnitMask::Lasting,
        own_file: false,
        reload: Reload::Unknown,
        no_boot_switch: None,
    });

    let start = service(
        UnitChange::Start,
        UnitScope::System,
        &unit(),
        masked,
        &Snapshot::default(),
    )
    .unwrap_err();

    assert_eq!(start.exit(), Exit::PageRule);
    assert!(start.message().contains("masked"), "{start:?}");

    let reload = service(
        UnitChange::Reload,
        UnitScope::System,
        &unit(),
        found(ActiveState::Inactive),
        &Snapshot::default(),
    )
    .unwrap_err();

    assert_eq!(reload.exit(), Exit::PageRule);
}

/// systemd's `CanReload` is no: the page greys Reload out.
#[test]
fn a_unit_without_reload_support_does_not_reload() {
    let refused = service(
        UnitChange::Reload,
        UnitScope::System,
        &unit(),
        UnitLookup::Found(FoundUnit {
            active: ActiveState::Active,
            mask: UnitMask::Off,
            own_file: false,
            reload: Reload::Unsupported,
            no_boot_switch: None,
        }),
        &Snapshot::default(),
    )
    .unwrap_err();

    assert_eq!(refused.exit(), Exit::PageRule);
    assert_eq!(
        refused.message(),
        "sshd.service cannot reload its configuration, restart it instead"
    );
}

#[test]
fn starting_a_running_service_is_nothing_to_do_and_ends_with_0() {
    let refused = service(
        UnitChange::Start,
        UnitScope::System,
        &unit(),
        found(ActiveState::Active),
        &Snapshot::default(),
    )
    .unwrap_err();

    assert_eq!(refused.exit(), Exit::Success);
    assert!(refused.message().contains("runs already"));
}

#[test]
fn stopping_a_stopped_service_is_nothing_to_do() {
    let refused = service(
        UnitChange::Stop,
        UnitScope::User,
        &unit(),
        found(ActiveState::Inactive),
        &Snapshot::default(),
    )
    .unwrap_err();

    assert_eq!(refused.exit(), Exit::Success);
}

#[test]
fn a_restart_runs_one_control_step() {
    let plan = service(
        UnitChange::Restart,
        UnitScope::System,
        &unit(),
        found(ActiveState::Active),
        &Snapshot::default(),
    )
    .unwrap();

    assert_eq!(plan.steps().len(), 1);
    assert!(matches!(
        plan.steps()[0].action,
        PlannedAction::Root(RootAction::ControlUnits {
            operation: UnitOperation::Restart,
            units: _,
        })
    ));
}

#[test]
fn enable_and_mask_plan_a_change() {
    for change in [UnitChange::Enable, UnitChange::Mask] {
        let plan = service(
            change,
            UnitScope::System,
            &unit(),
            found(ActiveState::Inactive),
            &Snapshot::default(),
        )
        .unwrap();

        assert_ne!(plan.steps().len(), 0, "{change:?} planned nothing");
    }
}

#[test]
fn an_unknown_task_is_not_available() {
    assert!(matches!(task("no-such-task"), Err(Refused::Unknown(_))));
}

#[test]
fn a_destructive_repair_wants_its_name_typed_after_the_page_s_risk() {
    let typed = |id| typed_task(task(id).unwrap());
    let repair = typed("remote-full-fix").unwrap();
    assert_eq!(repair.name, "remote-full-fix");
    assert!(
        repair
            .risk
            .contains("every installed package is downloaded"),
        "{repair:?}"
    );

    let cache = typed("clean-package-cache").unwrap();
    assert_eq!(cache.name, "clean-package-cache");
    assert!(!cache.risk.contains("cannot be undone"), "{cache:?}");

    assert_eq!(typed("refresh-keyring"), None);
}

#[test]
fn a_unit_the_system_does_not_have_is_not_available() {
    for change in [UnitChange::Start, UnitChange::Enable, UnitChange::Mask] {
        let refused = service(
            change,
            UnitScope::System,
            &UnitName::new("sshdd.service").unwrap(),
            UnitLookup::Missing,
            &Snapshot::default(),
        )
        .unwrap_err();

        assert_eq!(refused.exit(), Exit::Unavailable, "{change:?}");
        assert!(refused.message().contains("services list"));
    }
}

#[test]
fn units_that_could_not_be_read_plan_nothing() {
    let refused = service(
        UnitChange::Restart,
        UnitScope::System,
        &unit(),
        UnitLookup::Unread,
        &Snapshot::default(),
    )
    .unwrap_err();

    assert_eq!(refused.exit(), Exit::Unavailable);
}

#[test]
fn an_unknown_name_hints_at_the_closest_known_one() {
    let refused = task("clean-package-cach").unwrap_err();
    assert_eq!(
        refused.message(),
        "no task is called `clean-package-cach`, see `maintenance list`\n\
         did you mean `clean-package-cache`?"
    );
    assert_eq!(refused.exit(), Exit::Unavailable);

    let far = task("x").unwrap_err();
    assert!(!far.message().contains('\n'));
}

#[test]
fn a_missing_service_suffix_is_hinted() {
    let refused = Refused::Unknown("there is no unit sshd".to_owned())
        .hinted("sshd", ["bluetooth.service", "sshd.service"]);

    assert!(refused.message().ends_with("did you mean `sshd.service`?"));
}

pub(super) fn kernel_system(default: &str) -> Snapshot {
    let mut snapshot = toolbox_core::testing::features::kernels::system();
    let text = toolbox_plan::testing::grub::LIMA_DEFAULT_GRUB.replacen(
        "GRUB_DEFAULT=0",
        &format!("GRUB_DEFAULT='{default}'"),
        1,
    );

    snapshot.insert(toolbox_state::boot::CurrentGrub(
        toolbox_plan::GrubState::read(&text),
    ));
    snapshot.insert(toolbox_state::packages::PackageGraph::default());
    snapshot
}

fn lima_menu() -> GrubMenu {
    GrubMenu::for_platform(
        toolbox_plan::testing::grub::LIMA_GRUB_CFG,
        GrubPlatform::Efi,
    )
}

/// The removal goes ahead, `GRUB_DEFAULT` stays as it is and the plan
/// comes with a warning.
#[test]
fn removing_the_kernel_grub_default_names_plans_with_a_warning() {
    let snapshot = kernel_system(
        "gnulinux-advanced-cd2fff21-4bb7-40f3-a158-406f545e11e6>gnulinux-linux-lts-advanced-cd2fff21-4bb7-40f3-a158-406f545e11e6",
    );

    let (kernels, _) = kernels_of(&snapshot).unwrap();
    let lts = PackageName::new("linux-lts").unwrap();
    let (planned, warned) = kernel(&kernels, &lts, KernelChange::Remove, &snapshot, || {
        Some(lima_menu())
    });

    let steps = format!("{:?}", planned.unwrap().steps());
    assert!(!steps.contains("SetGrubSettings"), "{steps}");
    let text = warned.unwrap();
    assert!(
        text.contains("GRUB_DEFAULT names the entry of linux-lts"),
        "{text}"
    );
    assert!(text.contains("first entry"), "{text}");

    let shipped = kernel_system("0");
    let (_, unwarned) = kernel(&kernels, &lts, KernelChange::Remove, &shipped, || {
        Some(lima_menu())
    });

    assert_eq!(unwarned, None);
}

#[test]
fn only_a_removal_reads_the_boot_menu() {
    let snapshot = kernel_system("0");
    let (kernels, _) = kernels_of(&snapshot).unwrap();
    let zen = PackageName::new("linux-zen").unwrap();

    let (planned, warning) = kernel(&kernels, &zen, KernelChange::Install, &snapshot, || {
        panic!("an install reads no boot menu")
    });

    planned.unwrap();
    assert_eq!(warning, None);
}
