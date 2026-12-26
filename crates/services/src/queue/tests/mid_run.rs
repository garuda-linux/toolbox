use toolbox_core::domains::Locales;
use toolbox_plan::{LocaleEntry, PlannedAction, RootAction};
use toolbox_state::locales::EnabledLocales;

use super::*;

/// The window reads the system in mid-run when it comes back to the front.
/// The locale is enabled by then, and `locale-gen` still fails.
#[test]
fn a_read_in_mid_run_keeps_the_change_whose_next_step_fails() {
    let locale = LocaleEntry::parse("de_DE.UTF-8 UTF-8").unwrap();
    let mut changes = ChangeSet::default();
    changes.want::<Locales>(locale.clone(), Toggle::On, &Snapshot::default());
    let mut queue = Queue::in_memory(changes);
    let plan = sendable(&queue);
    let generate = plan
        .steps()
        .iter()
        .find(|step| step.action == PlannedAction::Root(RootAction::GenerateLocales))
        .unwrap()
        .id;

    let mut enabled = Snapshot::default();
    enabled.insert(EnabledLocales(BTreeSet::from([locale])));

    drop(queue.sent(&plan, Mode::Run));
    queue.plan_started();
    queue.meet(&enabled);
    queue.plan_finished(Some(&|step| {
        if step == generate {
            StepEnd::Badly
        } else {
            StepEnd::Well
        }
    }));
    queue.meet(&enabled);

    let failed: Vec<bool> = queue
        .views()
        .iter()
        .map(|change| change.outcome.is_unfinished())
        .collect();

    assert_eq!(failed, [true]);
}
