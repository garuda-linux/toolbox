use toolbox_cli::args::{Confirm, UserArgs};
use toolbox_plan::{Toggle, UserName};
use toolbox_state::accounts::{AccountLockFlags, Accounts};

use super::super::{lock, with_lock_flags};
use super::{group_of, snapshot, user};

#[test]
fn a_second_admin_is_locked_once_the_helper_named_the_lock_flags() {
    let mut system = snapshot();
    let mut accounts = system.part::<Accounts>().unwrap().clone();
    accounts.users.push(user("grace", 1002));
    accounts.groups[3] = group_of("wheel", 998, &["ada", "grace"]);
    system.insert(accounts);
    let grace = UserArgs {
        user: "grace".parse().unwrap(),
        confirm: Confirm::default(),
    };

    lock(&grace, Toggle::On, &system).unwrap_err();

    let flags = || {
        let unlocked = ["ada", "grace"].map(|name| (UserName::new(name).unwrap(), Toggle::Off));
        Some(AccountLockFlags(unlocked.into()))
    };

    lock(
        &grace,
        Toggle::On,
        &with_lock_flags(&system, Toggle::On, flags),
    )
    .unwrap();
    with_lock_flags(&system, Toggle::Off, || panic!("an unlock needs no flags"));
}
