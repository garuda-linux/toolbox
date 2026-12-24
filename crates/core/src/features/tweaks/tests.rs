use toolbox_plan::{DnsProvider, GarudaUpdateFlag, ShellPath, Toggle, WifiBackend};
use toolbox_state::accounts::Accounts;
use toolbox_state::parts::AvailableShells;

use super::{Tweak, queue};
use crate::domains::{Dns, GarudaUpdateFlags, Hblock, WifiBackends};
use crate::features::users::Refusal;
use crate::test_support::{group, user, user_name};
use crate::testing::features::tweaks::system;
use crate::{ChangeSet, Single};

fn queued(tweak: Tweak) -> ChangeSet {
    let mut changes = ChangeSet::default();
    queue(&mut changes, tweak, &system()).unwrap();
    changes
}

/// The shell goes through the Users page's rules, so `/etc/shells` must
/// list it.
#[test]
fn a_shell_the_system_does_not_list_is_refused() {
    let mut snapshot = system();

    snapshot.insert(Accounts {
        users: vec![user("ada", 1000, 1000)],
        groups: vec![group("ada", 1000, &[])],
    });
    snapshot.insert(AvailableShells(vec![
        ShellPath::new("/usr/bin/bash").unwrap(),
    ]));
    let mut changes = ChangeSet::default();
    let shell = |path: &str| Tweak::Shell(user_name("ada"), ShellPath::new(path).unwrap());

    assert_eq!(
        queue(&mut changes, shell("/usr/bin/zsh"), &snapshot),
        Err(Refusal::ShellNotListed)
    );
    assert!(changes.is_empty());

    queue(&mut changes, shell("/usr/bin/bash"), &snapshot).unwrap();
    assert_eq!(changes.len(), 1);
}

#[test]
fn each_tweak_queues_its_domains_wish() {
    assert_eq!(
        queued(Tweak::Dns(DnsProvider::Quad9)).wish::<Dns>(&Single),
        Some(&DnsProvider::Quad9)
    );
    assert_eq!(
        queued(Tweak::Wifi(WifiBackend::Iwd)).wish::<WifiBackends>(&Single),
        Some(&WifiBackend::Iwd)
    );
    assert_eq!(
        queued(Tweak::Hblock(Toggle::On)).wish::<Hblock>(&Single),
        Some(&Toggle::On)
    );
    assert_eq!(
        queued(Tweak::Flag(GarudaUpdateFlag::NoCheckSpace, Toggle::On))
            .wish::<GarudaUpdateFlags>(&GarudaUpdateFlag::NoCheckSpace),
        Some(&Toggle::On)
    );
}

#[test]
fn a_tweak_the_system_has_is_not_queued() {
    for tweak in [
        Tweak::Dns(DnsProvider::Google),
        Tweak::Wifi(WifiBackend::WpaSupplicant),
        Tweak::Hblock(Toggle::Off),
        Tweak::Flag(GarudaUpdateFlag::UpdateAur, Toggle::On),
    ] {
        assert!(queued(tweak.clone()).is_empty(), "{tweak:?}");
    }
}
