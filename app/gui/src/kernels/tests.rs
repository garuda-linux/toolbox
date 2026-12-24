use toolbox_core::ChangeSet;
use toolbox_core::features::kernels::Refusal;
use toolbox_core::features::packages::aur::{self, AurNames};
use toolbox_core::features::packages::queue::Refusal as PackageRefusal;
use toolbox_core::features::toggles::Subject;
use toolbox_plan::Toggle;
use toolbox_state::aur::AurRoute;
use toolbox_state::packages::PackageGraph;

use super::Kernels;
use crate::command::{AppCommand, KernelCommand, KernelEdit};
use crate::page::PageId;
use crate::page_service::PageService as _;
use crate::pages::kernels::fixtures::{dkms, package, system};

fn toggle(kernel: &str, on: bool) -> AppCommand {
    AppCommand::Kernel(KernelCommand::Edit(KernelEdit::Toggle {
        kernel: package(kernel),
        on: Toggle::from_on(on),
    }))
}

#[test]
fn removing_the_running_kernel_is_refused_and_queues_nothing() {
    let mut kernels = Kernels::default();

    let handled = kernels.handle(&toggle("linux", false), &ChangeSet::default(), &system());

    assert!(handled.queued().is_none());
    let refused = kernels.refusal().unwrap();
    assert_eq!(refused.refusal, Refusal::Running);
    assert_eq!(refused.subject, Subject::Package(package("linux")));
}

#[test]
fn a_taken_click_answers_with_its_edit_and_clears_the_refusal() {
    let mut kernels = Kernels::default();
    kernels.handle(&toggle("linux", false), &ChangeSet::default(), &system());

    let handled = kernels.handle(&toggle("linux-zen", true), &ChangeSet::default(), &system());

    assert!(handled.queued().is_some_and(|edit| !edit.is_empty()));
    assert!(kernels.refusal().is_none());
}

#[test]
fn dismissing_takes_the_refusal_away() {
    let mut kernels = Kernels::default();
    kernels.handle(&toggle("linux", false), &ChangeSet::default(), &system());

    let handled = kernels.receive(
        &AppCommand::DismissRefusal(PageId::Kernels),
        &ChangeSet::default(),
        &system(),
    );

    assert!(handled.is_taken());
    assert!(kernels.refusal().is_none());
}

#[test]
fn modules_stay_while_dkms_is_asked_again() {
    let mut asked = dkms();
    asked.start_loading();
    let answered = Kernels::with_dkms(dkms());

    assert_eq!(
        Kernels::with_dkms(asked).dkms_entries(),
        answered.dkms_entries()
    );
    assert_eq!(answered.dkms_entries().len(), 2);
}

#[test]
fn another_page_s_command_is_not_taken() {
    let mut kernels = Kernels::default();

    let handled = kernels.handle(&AppCommand::ReadSystem, &ChangeSet::default(), &system());

    assert!(!handled.is_taken());
}

#[test]
fn a_removal_a_queued_build_needs_is_not_taken_back() {
    let (lts, rival) = (package("linux-lts"), package("linux-lts-git"));
    let mut snapshot = system();
    snapshot.insert(PackageGraph::default());
    snapshot.insert(AurRoute::Accepted);
    snapshot.insert(AurNames {
        names: [rival.clone()].into(),
        conflicts: [(rival.clone(), vec![lts.clone()])].into(),
    });

    let mut changes = ChangeSet::default();
    aur::toggle(&lts, Toggle::Off, &snapshot, &mut changes).unwrap();
    aur::toggle(&rival, Toggle::On, &snapshot, &mut changes).unwrap();

    let mut kernels = Kernels::default();
    let handled = kernels.handle(&toggle("linux-lts", true), &changes, &snapshot);

    assert!(handled.queued().is_none());
    let refused = kernels.refusal().unwrap();
    assert_eq!(refused.refusal, Refusal::Package(PackageRefusal::MakesRoom));
    assert_eq!(refused.subject, Subject::Package(rival));
}
