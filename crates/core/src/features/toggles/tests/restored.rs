//! Which restored config edits leave the queue, as no catalog offers them.

use std::collections::BTreeSet;
use std::sync::Arc;

use toolbox_plan::{ConfigReload, HomePath, Toggle, UserConfigEdit};
use toolbox_state::parts::{OfferedConfig, OfferedConfigs};
use toolbox_state::probes::FailedProbes;

use crate::domains::{UserConfigWish, UserConfigs};
use crate::features::{Unchecked, Why};
use crate::test_support::{entry_id, unit};
use crate::{ChangeSet, Snapshot};

fn edit(path: &str, content: &str) -> UserConfigEdit {
    UserConfigEdit::File {
        path: HomePath::new(path).unwrap(),
        content: content.parse().unwrap(),
    }
}

fn audio() -> UserConfigEdit {
    edit(".config/wireplumber/x.conf", "x\n")
}

fn wish() -> UserConfigWish {
    UserConfigWish::new(entry_id("audio"), Toggle::On, [unit("pipewire.service")])
        .with_reload(Some(ConfigReload::Kwin))
}

/// What the guards drop of `edit` and `wish` while the catalogs offer
/// [`audio`] alone.
fn dropped(edit: UserConfigEdit, wish: UserConfigWish) -> Vec<Why> {
    let mut system = Snapshot::default();
    system.insert(FailedProbes::default());
    system.insert(OfferedConfigs {
        configs: Arc::from([OfferedConfig {
            entry: entry_id("audio"),
            edit: audio(),
            restart: BTreeSet::from([unit("pipewire.service")]),
            reload: Some(ConfigReload::Kwin),
        }]),
        lacks_catalog: false,
    });

    let mut changes = ChangeSet::default();
    changes.want::<UserConfigs>(edit, wish, &system);

    Unchecked::all()
        .recheck(&mut changes, &system)
        .into_iter()
        .map(|gone| gone.why)
        .collect()
}

#[test]
fn an_edit_its_entry_offers_stays_on_and_off() {
    assert_eq!(dropped(audio(), wish()), []);

    let off = UserConfigWish {
        toggle: Toggle::Off,
        ..wish()
    };

    assert_eq!(dropped(audio(), off), []);
}

/// The list shows the title of the entry a change names, so another file must
/// not hide behind it.
#[test]
fn an_edit_that_is_not_the_one_of_its_entry_leaves() {
    let why = [Why::text("changes-why-setting-gone", "audio")];

    assert_eq!(dropped(edit(".bashrc", "x\n"), wish()), why);
    assert_eq!(
        dropped(edit(".config/wireplumber/x.conf", "y\n"), wish()),
        why
    );
}

#[test]
fn a_wish_its_entry_does_not_give_leaves() {
    let restarts_more = UserConfigWish {
        restart: BTreeSet::from([unit("pipewire.service"), unit("psd.service")]),
        ..wish()
    };

    let reloads_nothing = UserConfigWish {
        reload: BTreeSet::new(),
        ..wish()
    };

    for other in [restarts_more, reloads_nothing] {
        assert_eq!(
            dropped(audio(), other),
            [Why::text("changes-why-setting-gone", "audio")]
        );
    }
}

#[test]
fn an_edit_of_an_entry_no_catalog_has_leaves() {
    let gone = UserConfigWish {
        entry: entry_id("gone"),
        ..wish()
    };

    assert_eq!(
        dropped(audio(), gone),
        [Why::text("changes-why-setting-gone", "gone")]
    );
}
