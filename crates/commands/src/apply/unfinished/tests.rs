use toolbox_cli::Exit;
use toolbox_plan::{
    LocaleEntry, PackageName, Plan, PlannedAction, RootAction, StepId, TargetList, Toggle,
};

use super::{Ended, cut_off, unfinished};

fn locale() -> Plan {
    Plan::new(
        [
            RootAction::SetLocaleEnabled {
                locale: LocaleEntry::parse("fr_FR.UTF-8 UTF-8").unwrap(),
                enabled: Toggle::On,
            },
            RootAction::GenerateLocales,
        ]
        .map(PlannedAction::Root)
        .to_vec(),
    )
}

fn ended(plan: &Plan, well: usize) -> Ended {
    let ids: Vec<StepId> = plan.steps().iter().map(|step| step.id).collect();

    Ended {
        succeeded: ids.iter().take(well).copied().collect(),
        started: ids,
        ..Ended::early(Exit::Interrupted)
    }
}

#[test]
fn a_generation_that_did_not_finish_is_named_with_its_command() {
    let plan = locale();

    let text = unfinished(&plan, &ended(&plan, 1)).unwrap();

    assert_eq!(
        text,
        "the change is written, but \"Generate the locales\" did not finish\n\
         the same command does not run it again, so run it as root: locale-gen"
    );
}

/// The same command plans both steps again.
#[test]
fn a_run_that_changed_nothing_or_finished_leaves_nothing() {
    let plan = locale();

    assert_eq!(unfinished(&plan, &ended(&plan, 0)), None);
    assert_eq!(unfinished(&plan, &ended(&plan, 2)), None);
}

fn install(names: &[&str]) -> Plan {
    let names = names.iter().map(|name| PackageName::new(*name).unwrap());
    let packages = TargetList::new(names).unwrap();

    Plan::new(
        [
            RootAction::RefreshKeyring,
            RootAction::InstallPackages { packages },
        ]
        .map(PlannedAction::Root),
    )
}

fn stopped_in(plan: &Plan, step: u32) -> Ended {
    Ended {
        cancelled: Some(StepId::new(step)),
        ..ended(plan, 1)
    }
}

#[test]
fn a_stopped_install_names_the_packages_whose_setup_may_be_cut_off() {
    let plan = install(&["figlet", "cowsay"]);
    assert_eq!(
        cut_off(&plan, &stopped_in(&plan, 2)).unwrap(),
        "the install was stopped, so the setup of cowsay, figlet may be incomplete\n\
         install again to repair that: sudo pacman -S cowsay figlet"
    );

    let single = install(&["figlet"]);
    let text = cut_off(&single, &stopped_in(&single, 2)).unwrap();
    assert!(text.ends_with(": sudo pacman -S figlet"), "{text}");
}

#[test]
fn no_package_is_named_unless_its_install_was_stopped() {
    let plan = install(&["figlet"]);
    assert_eq!(cut_off(&plan, &ended(&plan, 2)), None);
    assert_eq!(cut_off(&plan, &stopped_in(&plan, 1)), None);

    // The run was stopped before the install started.
    let mut early = stopped_in(&plan, 2);
    early.started.pop();
    assert_eq!(cut_off(&plan, &early), None);
}
