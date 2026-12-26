use toolbox_catalog::ToggleCatalog;
use toolbox_cli::Exit;
use toolbox_core::features::discover::Apps;
use toolbox_plan::{PackageName, Toggle};
use toolbox_state::Snapshot;
use toolbox_state::parts::{InstalledPackages, SyncPackages};

use super::super::{Refused, app, toggle};
use super::{SWITCHES, shown};

const KDE_ONLY: &str = r#"
[[section]]
id = "windows"
title = "Windows"
icon = "x"

[[section.entry]]
id = "borderless"
title = "Borderless"
description = "B"
desktop = ["KDE"]
check = { package = "irqbalance" }
"#;

/// A system that offers irqbalance and not ananicy-cpp.
fn system() -> Snapshot {
    let mut system = Snapshot::default();
    system.insert(InstalledPackages::default());
    system.insert(SyncPackages(
        [PackageName::new("irqbalance").unwrap()].into(),
    ));
    system
}

fn unoffered() -> Refused {
    Refused::Unknown(
        "`ananicy-cpp` is in no configured repository, see `packages search`".to_owned(),
    )
}

#[test]
fn a_switch_no_repository_offers_is_refused_as_packages_install_refuses_it() {
    let catalog = ToggleCatalog::parse(SWITCHES, "settings.toml").unwrap();

    let refused = toggle(shown(&[&catalog]), "ananicy-cpp", Toggle::On, &system()).unwrap_err();
    let offered = toggle(shown(&[&catalog]), "irqbalance", Toggle::On, &system());
    let unread = toggle(
        shown(&[&catalog]),
        "ananicy-cpp",
        Toggle::On,
        &Snapshot::default(),
    );

    assert_eq!(refused, unoffered());
    assert_eq!(refused.exit(), Exit::Unavailable);
    drop(offered.unwrap());
    drop(unread.unwrap());
}

#[test]
fn an_app_no_repository_offers_is_refused_as_packages_install_refuses_it() {
    let apps = Apps::new(vec![ToggleCatalog::parse(SWITCHES, "apps.toml").unwrap()]);

    assert_eq!(
        app(&apps, "ananicy-cpp", Toggle::On, &system()).unwrap_err(),
        unoffered()
    );
    drop(app(&apps, "irqbalance", Toggle::On, &system()).unwrap());
}

#[test]
fn a_switch_of_another_desktop_is_unknown_as_to_toggle_show() {
    let catalog = ToggleCatalog::parse(KDE_ONLY, "settings.toml").unwrap();
    let catalogs = [&catalog];
    let kde = ["KDE".to_owned()];

    let refused = toggle(shown(&catalogs), "borderless", Toggle::Off, &system()).unwrap_err();
    let on_kde = super::Switches {
        catalogs: &catalogs,
        desktops: &kde,
    };

    assert_eq!(
        refused,
        Refused::Unknown("no switch is called `borderless`, see `toggle list`".to_owned())
    );
    drop(toggle(on_kde, "borderless", Toggle::On, &system()).unwrap());
}
