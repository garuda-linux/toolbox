use toolbox_cli::Exit;
use toolbox_plan::EntryId;
use toolbox_services::catalogs::Catalogs;
use toolbox_state::Snapshot;
use toolbox_state::parts::SyncPackages;

use super::apply;

#[test]
fn an_id_the_assistant_lacks_is_not_available() {
    let catalogs = Catalogs::from_env();
    let catalog = catalogs.setup.catalog.as_ref().unwrap();

    let refused = apply(
        catalog,
        &[EntryId::new("no-such-choice").unwrap()],
        &Snapshot::default(),
    )
    .unwrap_err();

    assert_eq!(refused.exit(), Exit::Unavailable);
}

#[test]
fn several_choices_land_in_one_plan() {
    let catalogs = Catalogs::from_env();

    let catalog = catalogs.setup.catalog.as_ref().unwrap();
    let ids: Vec<EntryId> = catalog
        .sections()
        .iter()
        .flat_map(toolbox_catalog::ToggleSection::entries)
        .take(2)
        .map(|entry| entry.id().clone())
        .collect();

    let one = apply(catalog, &ids[..1], &Snapshot::default())
        .unwrap()
        .plan();

    let both = apply(catalog, &ids, &Snapshot::default()).unwrap().plan();
    let text = |plan: &toolbox_plan::Plan| -> String {
        plan.steps()
            .iter()
            .flat_map(|step| step.action.command_lines())
            .collect::<Vec<_>>()
            .join("\n")
    };

    assert_eq!(both.steps().len(), 1);
    assert!(text(&one).contains("strawberry"), "{}", text(&one));
    assert!(!text(&one).contains("lollypop"), "{}", text(&one));
    assert!(text(&both).contains("strawberry"), "{}", text(&both));
    assert!(text(&both).contains("lollypop"), "{}", text(&both));
}

#[test]
fn a_typo_of_a_choice_hints_at_the_close_one() {
    let catalogs = Catalogs::from_env();
    let catalog = catalogs.setup.catalog.as_ref().unwrap();

    let refused = apply(
        catalog,
        &[EntryId::new("firefx").unwrap()],
        &Snapshot::default(),
    )
    .unwrap_err();

    assert!(
        refused.message().ends_with("did you mean `firefox`?"),
        "{refused:?}"
    );
}

#[test]
fn a_choice_no_repository_offers_is_refused_as_packages_install_refuses_it() {
    let catalogs = Catalogs::from_env();
    let catalog = catalogs.setup.catalog.as_ref().unwrap();
    let mut system = Snapshot::default();
    system.insert(SyncPackages::default());

    let refused = apply(catalog, &[EntryId::new("firefox").unwrap()], &system).unwrap_err();

    assert_eq!(refused.exit(), Exit::Unavailable);
    assert_eq!(
        refused.message(),
        "`firefox` is in no configured repository, see `packages search`"
    );
}
