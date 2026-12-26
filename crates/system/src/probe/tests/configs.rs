use std::collections::BTreeSet;
use std::sync::Arc;

use toolbox_plan::{ConfigWord, EntryId, HomePath, Toggle, UserConfigEdit};
use toolbox_state::parts::{OfferedConfig, OfferedConfigs, UserConfigStates};

use super::super::probe_snapshot;
use super::fakes::{FakePackages, sources};
use super::{host, installed};

#[test]
fn the_config_edits_of_the_catalogs_are_probed() {
    let edit = UserConfigEdit::JsonFlag {
        path: HomePath::new(".config/discord/settings.json").unwrap(),
        key: ConfigWord::new("SKIP_HOST_UPDATE").unwrap(),
    };

    let config = OfferedConfig {
        entry: EntryId::new("discord").unwrap(),
        edit: edit.clone(),
        restart: BTreeSet::new(),
        reload: None,
    };

    let offered = OfferedConfigs {
        configs: Arc::from([config]),
        ..OfferedConfigs::default()
    };

    let sources = sources(FakePackages::new(Ok(installed())), host()).with_configs(offered.clone());

    let (snapshot, issues) = probe_snapshot(&sources);

    assert_eq!(issues, Vec::new());
    assert_eq!(
        snapshot.part::<UserConfigStates>(),
        Some(&UserConfigStates(
            core::iter::once((edit, Toggle::On)).collect()
        ))
    );
    assert_eq!(snapshot.part::<OfferedConfigs>(), Some(&offered));
}
