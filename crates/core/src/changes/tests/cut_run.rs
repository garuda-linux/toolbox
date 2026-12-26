use toolbox_plan::LocaleEntry;
use toolbox_state::locales::EnabledLocales;

use super::*;
use crate::domains::{Locales, all};
use crate::{Outcome, SavedChanges, StepEnd, planned};

/// The queue a cut run leaves, read from its file on a system that shows
/// the wish after the first of two steps.
fn after_a_cut_run() -> (ChangeSet, Snapshot) {
    let locale = LocaleEntry::parse("de_DE.UTF-8 UTF-8").unwrap();
    let mut changes = ChangeSet::default();
    changes.want::<Locales>(locale.clone(), Toggle::On, &Snapshot::default());
    let (_, owners) = planned(&changes);
    changes.started(&owners);
    let text = serde_json::to_string(&changes.to_saved()).unwrap();

    let mut met = Snapshot::default();
    met.insert(EnabledLocales([locale].into()));
    let mut restored = ChangeSet::default();
    all().restore(&mut restored, &SavedChanges::parse(&text).unwrap(), &met);

    (restored, met)
}

fn outcomes(changes: &ChangeSet) -> Vec<Outcome> {
    changes.views().iter().map(|view| view.outcome).collect()
}

#[test]
fn a_started_change_stays_queued_as_a_failed_one_does() {
    let (mut changes, met) = after_a_cut_run();

    changes.reconcile(&met);
    assert_eq!(outcomes(&changes), [Outcome::Started]);

    let (_, owners) = planned(&changes);
    changes.finished(&owners, |_| StepEnd::NeverRan);
    changes.reconcile(&met);
    assert_eq!(outcomes(&changes), [Outcome::Started]);

    changes.finished(&owners, |_| StepEnd::Well);
    changes.reconcile(&met);
    assert_eq!(outcomes(&changes), []);
}
