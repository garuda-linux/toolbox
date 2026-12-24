use std::collections::BTreeSet;
use std::fs;
use std::os::unix::fs::{PermissionsExt as _, symlink};
use std::path::{Path, PathBuf};

use tempfile::TempDir;
use toolbox_plan::testing::accounts::PASSWD;
use toolbox_plan::{AccountId, Caller, InstallReason, LAST_USER_ID};

use super::{HOME, octopi, passwd_with_caller, system, uid};
use crate::aur::route::{RouteProblemError, route, route_user_id};
use crate::aur::{StageError, install};

const KINDS: [&str; 7] = [
    "NoAccount",
    "Passwd",
    "Home",
    "Cache",
    "Folder",
    "Foreign",
    "Shared",
];

/// One refused setup. `other_user` makes the caller the owner's next uid.
struct Case {
    kind: &'static str,
    /// What the message names.
    named: &'static str,
    other_user: bool,
    setup: fn(&Path),
}

fn user_id(raw: u32) -> AccountId {
    AccountId::new(raw).unwrap()
}

fn kind(problem: &RouteProblemError) -> &'static str {
    match problem {
        RouteProblemError::NoAccount(_) => "NoAccount",
        RouteProblemError::SystemAccount(_) => "SystemAccount",
        RouteProblemError::Passwd(_) => "Passwd",
        RouteProblemError::Home { home: _, error: _ } => "Home",
        RouteProblemError::Cache(_) => "Cache",
        RouteProblemError::Folder { name: _, error: _ } => "Folder",
        RouteProblemError::Foreign(_) => "Foreign",
        RouteProblemError::Shared(_) => "Shared",
    }
}

fn home(root: &Path) -> PathBuf {
    root.join(HOME)
}

fn cache(root: &Path) -> PathBuf {
    home(root).join(".cache")
}

fn elsewhere(root: &Path) -> PathBuf {
    let folder = root.join("elsewhere");
    fs::create_dir_all(&folder).unwrap();
    folder
}

fn cases() -> Vec<Case> {
    let mut all = early_cases();
    all.extend(late_cases());
    all
}

fn early_cases() -> Vec<Case> {
    vec![
        Case {
            kind: "NoAccount",
            named: "/etc/passwd",
            other_user: false,
            setup: |root| {
                // The capture may hold an account with the uid the tests run as.
                let caller = uid().to_string();
                let renumbered = PASSWD.replace("user:x:1000:1000:", "user:x:4242:1000:");
                let others: Vec<&str> = renumbered
                    .lines()
                    .filter(|line| line.split(':').nth(2) != Some(caller.as_str()))
                    .collect();

                fs::write(root.join("etc/passwd"), others.join("\n")).unwrap();
            },
        },
        Case {
            kind: "Passwd",
            named: "etc/passwd",
            other_user: false,
            setup: |root| fs::remove_file(root.join("etc/passwd")).unwrap(),
        },
        Case {
            kind: "Home",
            named: HOME,
            other_user: false,
            setup: |root| fs::remove_dir_all(home(root)).unwrap(),
        },
        Case {
            kind: "Home",
            named: HOME,
            other_user: false,
            setup: |root| {
                fs::remove_dir_all(home(root)).unwrap();
                symlink(elsewhere(root), home(root)).unwrap();
            },
        },
        Case {
            kind: "Cache",
            named: ".cache",
            other_user: false,
            setup: |root| {
                fs::remove_dir_all(cache(root)).unwrap();
                symlink(elsewhere(root), cache(root)).unwrap();
            },
        },
        Case {
            kind: "Shared",
            named: ".cache",
            other_user: false,
            setup: |root| {
                fs::set_permissions(cache(root), fs::Permissions::from_mode(0o775)).unwrap();
            },
        },
    ]
}

fn late_cases() -> Vec<Case> {
    vec![
        Case {
            kind: "Folder",
            named: "garuda-toolbox",
            other_user: false,
            setup: |root| {
                let folder = cache(root).join("garuda-toolbox");
                fs::remove_dir_all(&folder).unwrap();
                symlink(elsewhere(root), &folder).unwrap();
            },
        },
        Case {
            kind: "Folder",
            named: "aur-built",
            other_user: false,
            setup: |root| {
                let folder = cache(root).join("garuda-toolbox/aur-built");
                fs::remove_dir_all(&folder).unwrap();
                symlink(elsewhere(root), &folder).unwrap();
            },
        },
        Case {
            kind: "Foreign",
            named: HOME,
            other_user: true,
            setup: |_root| {},
        },
    ]
}

/// A root with the caller in passwd and the setup applied. The caller is
/// the next uid for `other_user`, so the folders of `uid()` are not its own.
fn refused(case: &Case) -> (TempDir, u32) {
    let (root, _folder) = system();
    passwd_with_caller(root.path());
    let caller = if case.other_user { uid() + 1 } else { uid() };

    if case.other_user {
        let passwd = root.path().join("etc/passwd");
        let text = fs::read_to_string(&passwd).unwrap().replace(
            &format!("user:x:{}:1000:", uid()),
            &format!("user:x:{caller}:1000:"),
        );

        fs::write(passwd, text).unwrap();
    }

    (case.setup)(root.path());
    (root, caller)
}

#[test]
fn a_plain_home_with_a_cache_passes() {
    let (root, _folder) = system();
    passwd_with_caller(root.path());

    let found = route(root.path(), user_id(uid())).unwrap();

    assert_eq!(found.missing, Vec::<&str>::new());
}

#[test]
fn a_home_without_the_garuda_folders_passes() {
    let (root, _folder) = system();
    passwd_with_caller(root.path());
    fs::remove_dir_all(cache(root.path()).join("garuda-toolbox")).unwrap();

    let found = route(root.path(), user_id(uid())).unwrap();

    assert_eq!(found.missing, ["garuda-toolbox", "aur-built"]);
}

/// A new account has no `.cache` yet. The build makes it, as it makes the
/// folders below.
#[test]
fn a_home_without_a_cache_passes() {
    let (root, _folder) = system();
    passwd_with_caller(root.path());
    fs::remove_dir_all(cache(root.path())).unwrap();

    let found = route(root.path(), user_id(uid())).unwrap();

    assert_eq!(found.missing, [".cache", "garuda-toolbox", "aur-built"]);
}

#[test]
fn each_refused_setup_gives_its_own_problem() {
    for case in cases() {
        let (root, caller) = refused(&case);

        let problem = route(root.path(), user_id(caller)).unwrap_err();

        assert_eq!(kind(&problem), case.kind, "{problem}");
    }
}

/// The helper's own path: `install` looks the home up and stages it.
#[test]
fn the_helper_refuses_what_the_check_refuses_with_the_same_message() {
    for case in cases() {
        let (root, caller) = refused(&case);
        let problem = route(root.path(), user_id(caller)).unwrap_err();

        let stage = install(
            root.path(),
            Caller::new(caller),
            octopi(InstallReason::Explicit),
            |_command| panic!("pacman ran on a refused route"),
        )
        .unwrap_err();

        assert_eq!(
            StageError::from(problem).to_string(),
            stage.to_string(),
            "{}",
            case.kind
        );
        assert!(stage.to_string().contains(case.named), "{stage}");
    }
}

#[test]
fn every_problem_has_a_setup_that_produces_it() {
    let mut produced = BTreeSet::new();
    for case in cases() {
        let (root, caller) = refused(&case);
        produced.insert(kind(&route(root.path(), user_id(caller)).unwrap_err()));
    }

    assert_eq!(produced, KINDS.into_iter().collect());
}

/// The helper looks for the build in the home `/etc/passwd` names, so the
/// user side builds there too, whatever `HOME` says.
#[test]
fn the_user_side_builds_in_the_home_passwd_names() {
    let (root, _folder) = system();
    passwd_with_caller(root.path());

    assert_eq!(
        crate::aur::route::home_below(root.path(), user_id(uid())).ok(),
        Some(home(root.path()))
    );
    assert!(matches!(
        crate::aur::route::home_below(root.path(), user_id(uid() + 7)),
        Err(RouteProblemError::NoAccount(_))
    ));
}

/// Root and `nobody` get what an id without an entry gets. A uid past the
/// range of people is an account, as it is for the helper.
#[test]
fn root_and_nobody_have_no_account_on_the_route() {
    for raw in [0, 0xFFFE] {
        assert!(
            matches!(route_user_id(raw), Err(RouteProblemError::NoAccount(id)) if id == raw),
            "{raw}"
        );
    }

    assert_eq!(route_user_id(1000).ok(), Some(user_id(1000)));
    assert_eq!(
        route_user_id(LAST_USER_ID + 1).ok(),
        Some(user_id(LAST_USER_ID + 1))
    );
}

/// The helper takes no system account as its caller, so the app refuses
/// one too.
#[test]
fn a_system_account_is_refused_on_the_route() {
    assert!(matches!(
        route_user_id(999),
        Err(RouteProblemError::SystemAccount(999))
    ));
    assert_eq!(Caller::new(999), None);
}

/// The helper knows who asked, so the step names the account it refuses.
#[test]
fn a_system_account_is_named_in_the_step_message() {
    let stage = StageError::from(route_user_id(999).unwrap_err());

    assert!(matches!(
        stage,
        StageError::Route(RouteProblemError::SystemAccount(999))
    ));
    assert_eq!(
        stage.to_string(),
        "user id 999 is a system account, and the helper builds only for people"
    );
}
