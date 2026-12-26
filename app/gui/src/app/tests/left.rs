//! A refusal goes with the page it stands on.

use egui_kittest::Harness;
use toolbox_core::features::kernels::Refusal;
use toolbox_core::features::toggles::Subject;

use super::{App, Setup, launch, send};
use crate::app::StartState;
use crate::command::AppCommand;
use crate::kernels::KernelRefusal;
use crate::page::PageId;
use crate::page_service::Answer;

fn refuse(harness: &mut Harness<'_, App>) {
    let refused = KernelRefusal::new(
        Refusal::DefaultQueued,
        Subject::Package("linux".parse().unwrap()),
    );

    harness
        .state_mut()
        .services
        .kernels
        .set_refusal(Some(refused));
}

#[test]
fn a_refusal_goes_when_its_page_is_left() {
    let mut harness = launch(Setup {
        start: StartState {
            open: Some(PageId::Kernels),
            ..StartState::default()
        },
        ..Setup::default()
    });

    refuse(&mut harness);
    harness.run();
    assert!(harness.state().services.kernels.refusal().is_some());

    send(
        &mut harness,
        AppCommand::Answer(Answer::ShowPage(PageId::Home)),
    );

    harness.step();
    assert!(harness.state().services.kernels.refusal().is_none());
}

/// A click on one page may bring the user to another that says why it was
/// refused.
#[test]
fn a_refusal_waits_on_the_page_that_opens() {
    let mut harness = launch(Setup {
        start: StartState {
            open: Some(PageId::Home),
            ..StartState::default()
        },
        ..Setup::default()
    });

    harness.run();
    refuse(&mut harness);
    send(
        &mut harness,
        AppCommand::Answer(Answer::ShowPage(PageId::Kernels)),
    );

    harness.run();
    assert!(harness.state().services.kernels.refusal().is_some());
}
