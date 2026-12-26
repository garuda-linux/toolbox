use toolbox_core::ChangeSet;
use toolbox_core::domains::Packages;
use toolbox_core::features::kernels;
use toolbox_core::features::toggles::Subject;
use toolbox_core::testing::Queue as _;
use toolbox_plan::{PackageName, Toggle};
use toolbox_state::Snapshot;

use super::{Refused, Shown as _, Slot, queue_or_refuse};
use crate::command::AppCommand;

fn firefox() -> PackageName {
    "firefox".parse().unwrap()
}

#[test]
fn a_taken_click_is_an_edit_and_clears_the_refusal() {
    let mut slot = Slot::default();
    slot.set(Some(Refused {
        refusal: kernels::Refusal::LastKernel,
        subject: firefox(),
    }));

    let handled = queue_or_refuse(
        &mut slot,
        AppCommand::ReadSystem,
        firefox(),
        &ChangeSet::default(),
        |changes| {
            changes.want::<Packages>(firefox(), Toggle::On, &Snapshot::default());
            Ok(())
        },
    );

    assert!(slot.get().is_none());
    assert_eq!(handled.queued().map(ChangeSet::len), Some(1));
}

#[test]
fn a_refused_click_keeps_the_queue_and_names_why() {
    let mut slot = Slot::default();

    let handled = queue_or_refuse(
        &mut slot,
        AppCommand::ReadSystem,
        firefox(),
        &ChangeSet::default(),
        |changes| {
            changes.want::<Packages>(firefox(), Toggle::On, &Snapshot::default());

            Err(kernels::Refusal::Running)
        },
    );

    assert!(handled.queued().is_none());
    assert_eq!(
        slot.get(),
        Some(&Refused {
            refusal: kernels::Refusal::Running,
            subject: firefox(),
        })
    );
}

#[test]
fn the_text_names_the_subject() {
    let ctx = egui::Context::default();
    let refused = Refused {
        refusal: kernels::Refusal::Running,
        subject: Subject::Package(firefox()),
    };

    assert!(
        refused.text(&ctx).contains("firefox"),
        "{}",
        refused.text(&ctx)
    );
}
