use super::super::{State, checks};
use super::{find, healthy};

#[test]
fn unreadable_pacman_databases_and_no_repositories_are_problems() {
    let mut facts = healthy();
    facts.pacman.synced = 0;
    let none = checks(&facts);
    assert_eq!(find(&none, "pacman databases").state, State::Problem);
    assert_eq!(
        find(&none, "pacman databases").hint.as_deref(),
        Some("sync them with a full update: garuda-toolbox update")
    );

    facts.pacman.local = false;
    assert_eq!(
        find(&checks(&facts), "pacman databases").state,
        State::Problem
    );
}

#[test]
fn a_broken_repository_database_is_named() {
    let mut facts = healthy();
    facts.pacman.unread = vec!["core".to_owned(), "extra".to_owned()];
    let found = checks(&facts);
    let pacman = find(&found, "pacman databases");

    assert_eq!(pacman.state, State::Problem);
    assert_eq!(
        pacman.text,
        "missing or broken: core, extra. Their packages show nowhere"
    );
    assert_eq!(
        pacman.hint.as_deref(),
        Some("download them again with a full update: sudo pacman -Syyu")
    );
}

#[test]
fn a_pacman_conf_that_cannot_be_read_or_names_no_repository_is_the_problem() {
    for (configured, said) in [(None, "cannot be read"), (Some(0), "names no repository")] {
        let mut facts = healthy();
        facts.pacman.configured = configured;
        facts.pacman.local = false;
        let found = checks(&facts);
        let pacman = find(&found, "pacman databases");

        assert_eq!(pacman.state, State::Problem);
        assert!(
            pacman.text.starts_with(&format!("/etc/pacman.conf {said}")),
            "{}",
            pacman.text
        );
        assert!(pacman.hint.as_deref().unwrap().contains("/etc/pacman.conf"));
    }
}

/// libalpm opens no repository beside a broken local database, and a full
/// update downloads nothing for that one.
#[test]
fn a_broken_local_database_is_not_blamed_on_the_repositories() {
    let mut facts = healthy();
    facts.pacman.local = false;
    facts.pacman.unread = vec!["core".to_owned()];
    let found = checks(&facts);
    let pacman = find(&found, "pacman databases");

    assert!(pacman.text.starts_with("the local database cannot be read"));
    assert!(!pacman.hint.as_deref().unwrap().contains("Syyu"));
}
