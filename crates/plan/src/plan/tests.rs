use super::{Plan, PlannedAction, Segment, StepId};
use crate::{PackageName, Questions, RemoteAction, RootAction, TargetList, Upgrader, UserAction};

fn user_step() -> PlannedAction {
    PlannedAction::User(UserAction::UpgradeAur)
}

/// Each segment's runner and how many steps it holds.
fn shape(plan: Plan) -> Vec<(&'static str, usize)> {
    plan.into_segments()
        .iter()
        .map(|segment| match segment {
            Segment::Root(steps) => ("root", steps.len()),
            Segment::User(steps) => ("user", steps.len()),
        })
        .collect()
}

#[test]
fn steps_are_numbered_from_one_in_order() {
    let plan = Plan::new([
        PlannedAction::Root(RootAction::RefreshKeyring),
        PlannedAction::Root(RootAction::CleanPackageCache),
    ]);

    let ids: Vec<StepId> = plan.steps().iter().map(|step| step.id).collect();
    assert_eq!(ids, [StepId::new(1), StepId::new(2)]);
}

#[test]
fn consecutive_root_steps_share_one_segment() {
    let plan = Plan::new([
        PlannedAction::Root(RootAction::RefreshKeyring),
        PlannedAction::Root(RootAction::CleanPackageCache),
        user_step(),
        PlannedAction::Root(RootAction::RemoveOrphans),
    ]);

    assert_eq!(shape(plan), [("root", 2), ("user", 1), ("root", 1)]);
}

#[test]
fn segments_keep_the_step_ids() {
    let plan = Plan::new([user_step(), PlannedAction::Root(RootAction::RefreshKeyring)]);

    let segments = plan.into_segments();
    let Some(Segment::Root(steps)) = segments.get(1) else {
        panic!("second segment should be root: {segments:?}");
    };

    assert_eq!(steps[0].id, StepId::new(2));
}

#[test]
fn an_empty_plan_has_no_segments() {
    let plan = Plan::new([]);

    assert!(plan.is_empty());
    assert_eq!(plan.into_segments(), Vec::<Segment>::new());
}

#[test]
fn a_step_shows_the_commands_its_runner_executes() {
    let root = PlannedAction::Root(RootAction::CleanPackageCache);
    let user = user_step();

    assert_eq!(
        root.command_lines(),
        [
            "paccache -ruk0",
            "paccache -rk1",
            "rm -r /var/cache/pacman/pkg/download-??????  # only while no package program uses them"
        ]
    );
    assert_eq!(user.command_lines(), ["paru --sudo pkexec -Sua"]);
}

#[test]
fn a_step_of_several_programs_shows_one_line_each() {
    let action = PlannedAction::Root(RootAction::SetHblock {
        enabled: crate::Toggle::Off,
    });

    assert_eq!(
        action.command_lines(),
        [
            "systemctl disable --now -- hblock.timer",
            "hblock -S none -D none"
        ]
    );
}

#[test]
fn consecutive_user_steps_share_one_segment() {
    let plan = Plan::new([user_step(), user_step()]);

    assert_eq!(shape(plan), [("user", 2)]);
}

/// The second try after pkexec could not ask: what ended well stays done,
/// the rest keeps its number, so the outcomes of both tries add up.
#[test]
fn a_plan_without_the_steps_that_ended_well_keeps_the_ids() {
    let plan = Plan::new([
        user_step(),
        PlannedAction::Root(RootAction::RefreshKeyring),
        PlannedAction::Root(RootAction::RemoveOrphans),
        user_step(),
    ]);

    let rest = plan.without(&[StepId::new(1), StepId::new(3)]);

    let ids: Vec<StepId> = rest.steps().iter().map(|step| step.id).collect();
    assert_eq!(ids, [StepId::new(2), StepId::new(4)]);
}

/// Nobody answers an upgrade a script started.
#[test]
fn an_unattended_plan_upgrades_without_questions_and_keeps_the_rest() {
    let plan = Plan::new([
        PlannedAction::Root(RootAction::RefreshKeyring),
        PlannedAction::Root(RootAction::UpgradeSystem {
            upgrader: Upgrader::GarudaUpdate,
        }),
        PlannedAction::Root(RootAction::GarudaUpdateRemote {
            action: RemoteAction::Keyring,
            questions: Questions::Asked,
        }),
    ])
    .unattended();

    let lines: Vec<String> = plan
        .steps()
        .iter()
        .flat_map(|step| step.action.command_lines())
        .collect();

    assert_eq!(
        lines,
        [
            "pacman-key --refresh-keys",
            "GARUDA_UPDATE_TOOLBOX=1 garuda-update --skip-mirrorlist --noconfirm",
            "GARUDA_UPDATE_TOOLBOX=1 PACMAN_NOCONFIRM=1 garuda-update remote keyring",
        ]
    );
}

/// Pacman cannot install a package of the AUR by its name.
#[test]
fn a_step_is_installed_again_by_the_program_that_knows_its_packages() {
    let packages = || {
        let names = ["figlet", "cowsay"].map(|name| PackageName::new(name).unwrap());
        TargetList::new(names).unwrap()
    };

    let repository = PlannedAction::Root(RootAction::InstallPackages {
        packages: packages(),
    });

    let aur = PlannedAction::User(UserAction::InstallAur {
        packages: packages(),
    });

    assert_eq!(
        repository.reinstall_command().as_deref(),
        Some("sudo pacman -S cowsay figlet")
    );
    assert_eq!(
        aur.reinstall_command().as_deref(),
        Some("paru -S cowsay figlet")
    );
    assert_eq!(user_step().reinstall_command(), None);
}
