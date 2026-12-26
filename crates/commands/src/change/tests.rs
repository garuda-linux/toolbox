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
use toolbox_plan::{Plan, PlannedAction, RootAction, Toggle, UnitName, UnitOperation, UnitScope};
use toolbox_state::Snapshot;
use toolbox_state::parts::{EnabledUnits, InstalledPackages};
use toolbox_state::services::{ActiveState, Reload, UnitMask};

use super::{FoundUnit, Refused, Switches, UnitLookup, at_once, control, task, toggle, typed_task};

const STOPPED: FoundUnit = FoundUnit {
    active: ActiveState::Inactive,
    mask: UnitMask::Off,
    own_file: false,
    reload: Reload::Unknown,
    no_boot_switch: None,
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

/// The plan of `services`, of a change that runs at once and of one that a
/// queue holds.
fn service(
    change: UnitChange,
    scope: UnitScope,
    unit: &UnitName,
    lookup: UnitLookup,
    snapshot: &Snapshot,
) -> Result<Plan, Refused> {
    at_once(change).map_or_else(
        || super::service(change, scope, unit, lookup, snapshot).map(|queued| queued.plan()),
        |operation| control(operation, scope, unit, lookup),
    )
}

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
    UnitLookup::Found(FoundUnit { active, ..STOPPED })
}

/// The page greys both out, so neither plans a step that fails.
#[test]
fn a_masked_unit_does_not_start_and_a_stopped_one_does_not_reload() {
    let masked = UnitLookup::Found(FoundUnit {
        mask: UnitMask::Lasting,
        ..STOPPED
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
            reload: Reload::Unsupported,
            ..STOPPED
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
