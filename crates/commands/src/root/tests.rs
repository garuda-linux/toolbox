use std::path::PathBuf;

use toolbox_services::apply::{HelperLauncher, Launcher as _};
use toolbox_services::i18n::FALLBACK;
use toolbox_system::pkexec::Refusal;

use super::Root;

/// Where pkexec cannot raise at all, the first try goes through sudo already,
/// whose refusals end with 1.
#[test]
fn wrong_passwords_at_sudo_are_a_refusal() {
    let helper = HelperLauncher::from_process(FALLBACK)
        .with_sudo(PathBuf::from("/usr/bin/sudo"))
        .unwrap();

    let sudo = Root {
        helper,
        pkexec: false,
    };

    assert!(sudo.may_refuse(Some(1_i32)));
    assert_eq!(
        sudo.refusal(Some(1_i32), "sudo: 3 incorrect password attempts"),
        Some(Refusal::Denied)
    );
}
