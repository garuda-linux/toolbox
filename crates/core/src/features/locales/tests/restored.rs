//! A queue restored from disk never met the page's guards: the locale
//! guards run over it once the enabled locales are known.

use toolbox_plan::Toggle;
use toolbox_state::locales::{CurrentSystemLocale, EnabledLocales};
use toolbox_state::probes::{FailedProbes, Probe};

use super::{entries, snapshot, toggle};
use crate::domains::{Locales, SystemLocales};
use crate::features::Rejected;
use crate::features::locales::recheck;
use crate::features::locales::view::system_queued;
use crate::test_support::{count, locale, locale_entry};
use crate::{ChangeSet, Single, Snapshot};

fn reasons(dropped: &[Rejected]) -> Vec<&'static str> {
    dropped.iter().filter_map(|gone| gone.why.text).collect()
}

#[test]
fn a_restored_switch_off_of_the_system_language_locale_is_dropped() {
    let snapshot = snapshot(
        &["en_US.UTF-8 UTF-8", "de_DE.UTF-8 UTF-8"],
        Some("en_US.utf8"),
    );

    let mut changes = ChangeSet::default();

    // A queue from disk never met the guard, so the change is queued whole.
    changes.want::<Locales>(locale_entry("en_US.UTF-8 UTF-8"), Toggle::Off, &snapshot);

    assert_eq!(changes.len(), 1);

    recheck(&mut changes, &snapshot).unwrap();
    assert!(changes.is_empty());
}

#[test]
fn a_restored_switch_off_of_the_last_locale_is_dropped() {
    let snapshot = snapshot(&["en_US.UTF-8 UTF-8"], None);

    let mut changes = ChangeSet::default();

    changes.want::<Locales>(locale_entry("en_US.UTF-8 UTF-8"), Toggle::Off, &snapshot);
    assert_eq!(changes.len(), 1);

    recheck(&mut changes, &snapshot).unwrap();
    assert!(changes.is_empty());
}

#[test]
fn an_allowed_restored_switch_off_keeps_its_wish() {
    let snapshot = snapshot(
        &["en_US.UTF-8 UTF-8", "de_DE.UTF-8 UTF-8"],
        Some("en_US.utf8"),
    );

    let mut changes = ChangeSet::default();

    toggle(
        &locale_entry("de_DE.UTF-8 UTF-8"),
        Toggle::Off,
        &mut changes,
        &snapshot,
    )
    .unwrap();

    assert_eq!(count(recheck(&mut changes, &snapshot)), Some(0));
    assert_eq!(changes.len(), 1);
}

#[test]
fn a_restored_switch_on_is_kept() {
    let snapshot = snapshot(&["en_US.UTF-8 UTF-8"], None);
    let mut changes = ChangeSet::default();

    toggle(
        &locale_entry("de_DE.UTF-8 UTF-8"),
        Toggle::On,
        &mut changes,
        &snapshot,
    )
    .unwrap();
    assert_eq!(count(recheck(&mut changes, &snapshot)), Some(0));
    assert_eq!(changes.len(), 1);
}

/// The locale to go could be the language of the system.
#[test]
fn an_unread_system_language_drops_the_switch_offs_and_the_language() {
    let mut unread = Snapshot::default();
    unread.insert(EnabledLocales(entries(&["de_DE.UTF-8 UTF-8"])));
    unread.insert(FailedProbes::new([Probe::SystemLocale]));

    let mut changes = ChangeSet::default();
    changes.want::<Locales>(locale_entry("de_DE.UTF-8 UTF-8"), Toggle::Off, &unread);
    changes.want::<Locales>(locale_entry("en_GB.UTF-8 UTF-8"), Toggle::On, &unread);

    changes.want::<SystemLocales>(Single, locale("de_DE.UTF-8"), &unread);

    let dropped = recheck(&mut changes, &unread).unwrap();

    assert_eq!(reasons(&dropped), ["changes-why-part-unread"; 2]);
    assert_eq!(system_queued(&changes), None);
    assert_eq!(
        changes.queued::<Locales>(),
        [(locale_entry("en_GB.UTF-8 UTF-8"), Toggle::On)]
    );
}

#[test]
fn a_restored_system_language_without_its_locale_is_dropped() {
    let snapshot = snapshot(&["en_US.UTF-8 UTF-8"], Some("en_US.UTF-8"));
    let mut changes = ChangeSet::default();
    changes.want::<SystemLocales>(Single, locale("de_DE.UTF-8"), &snapshot);

    let dropped = recheck(&mut changes, &snapshot).unwrap();

    assert_eq!(reasons(&dropped), ["locales-refused-not-enabled"]);
    assert!(changes.is_empty());
}

/// The queued locale counts though the list of those glibc offers is unread.
#[test]
fn a_restored_system_language_stays_with_its_queued_locale() {
    let mut unlisted = Snapshot::default();
    unlisted.insert(EnabledLocales(entries(&["en_US.UTF-8 UTF-8"])));
    unlisted.insert(CurrentSystemLocale(Some(locale("en_US.UTF-8"))));
    unlisted.insert(FailedProbes::new([Probe::SupportedLocales]));

    let mut changes = ChangeSet::default();
    changes.want::<Locales>(locale_entry("de_DE.UTF-8 UTF-8"), Toggle::On, &unlisted);
    changes.want::<SystemLocales>(Single, locale("de_DE.UTF-8"), &unlisted);

    assert_eq!(count(recheck(&mut changes, &unlisted)), Some(0));
    assert_eq!(changes.len(), 2);
}

/// The queued language would have freed the locale of the current one.
#[test]
fn a_dropped_system_language_keeps_the_locale_of_the_current_one() {
    let snapshot = snapshot(
        &["en_US.UTF-8 UTF-8", "en_GB.UTF-8 UTF-8"],
        Some("en_US.UTF-8"),
    );

    let mut changes = ChangeSet::default();
    changes.want::<Locales>(locale_entry("en_US.UTF-8 UTF-8"), Toggle::Off, &snapshot);
    changes.want::<SystemLocales>(Single, locale("de_DE.UTF-8"), &snapshot);

    let dropped = recheck(&mut changes, &snapshot).unwrap();

    assert_eq!(
        reasons(&dropped),
        [
            "locales-refused-not-enabled",
            "locales-refused-system-locale"
        ]
    );
    assert!(changes.is_empty());
}
