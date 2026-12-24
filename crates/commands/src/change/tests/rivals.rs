use toolbox_catalog::ToggleCatalog;
use toolbox_core::ChangeSet;
use toolbox_plan::{EntryId, Toggle};
use toolbox_state::Snapshot;
use toolbox_state::accounts::{Accounts, CurrentUser};

use super::super::staying;
use crate::testing::{group_of, user};

/// Turning on fish should turn off the membership of ada's own group.
const RIVALS: &str = r#"
[[section]]
id = "shells"
title = "Shells"
icon = "x"

[[section.entry]]
id = "primary-group"
title = "Primary group"
description = "G"
check = { group = "ada" }

[[section.entry]]
id = "fish"
title = "Fish"
description = "S"
check = { package = "fish" }
conflicts = ["primary-group"]
"#;

#[test]
fn a_switch_that_stays_on_beside_its_rival_is_named_with_the_reason() {
    let catalog = ToggleCatalog::parse(RIVALS, "test.toml").unwrap();
    let ids = [EntryId::new("fish").unwrap()];

    let mut system = Snapshot::default();
    system.insert(CurrentUser("ada".parse().unwrap()));
    system.insert(Accounts {
        users: vec![user("ada", 1000)],
        groups: vec![group_of("ada", 1000, &["ada"])],
    });

    let notes = |want| staying(&[&catalog], &ids, want, &system, &ChangeSet::default());

    let [note] = notes(Toggle::On).try_into().unwrap();
    assert!(
        note.starts_with("`primary-group` conflicts with `fish` but stays on: "),
        "{note}"
    );
    assert!(note.contains("primary group"), "{note}");
    assert_eq!(notes(Toggle::Off), Vec::<String>::new());
}
