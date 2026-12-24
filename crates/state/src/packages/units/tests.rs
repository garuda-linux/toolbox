use toolbox_plan::{PackageName, UnitName, UnitScope};

use super::UnitOwners;

fn unit(name: &str) -> UnitName {
    UnitName::new(name).unwrap()
}

#[test]
fn a_unit_and_an_instance_of_a_template_name_their_package() {
    let systemd = PackageName::new("systemd").unwrap();
    let owners = UnitOwners {
        system: [
            (unit("getty@.service"), systemd.clone()),
            (unit("systemd-oomd.service"), systemd.clone()),
        ]
        .into(),
        ..UnitOwners::default()
    };

    let owner = |scope, name| owners.owner(scope, &unit(name));

    assert_eq!(
        owner(UnitScope::System, "systemd-oomd.service"),
        Some(&systemd)
    );
    assert_eq!(
        owner(UnitScope::System, "getty@tty1.service"),
        Some(&systemd)
    );
    assert_eq!(owner(UnitScope::User, "systemd-oomd.service"), None);
    assert_eq!(owner(UnitScope::System, "acpid.service"), None);
}
