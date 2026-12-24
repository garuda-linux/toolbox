use clap::Parser as _;
use toolbox_cli::args::{Cli, Command};
use toolbox_cli::confirm::Typed;
use toolbox_cli::queued;
use toolbox_core::ChangeSet;
use toolbox_state::Snapshot;
use toolbox_state::parts::EnabledUnits;

use super::{NotQueued, queueable};
use crate::parity::{AT_ONCE, COMMANDS};

fn command(words: &[&str]) -> Command {
    let argv = core::iter::once("garuda-toolbox").chain(words.iter().copied());
    Cli::try_parse_from(argv).unwrap().command.unwrap()
}

#[test]
fn every_kind_of_change_the_window_queues_can_be_queued_here() {
    for (domain, words) in COMMANDS {
        let typed = command(words);

        assert!(
            queueable(&typed).is_ok(),
            "`{domain}`: `queue add {}` is refused",
            words.join(" ")
        );
    }
}

/// The completion of `queue add` offers these. An argument stands for each
/// command, so one that is no longer queued fails here.
#[test]
fn the_completion_offers_what_can_be_queued() {
    for path in queued::COMMANDS {
        let arguments: &[&str] = match *path {
            ["toggle", _] => &["pipewire-support"],
            ["apps" | "packages", _] => &["firefox"],
            ["services", _] => &["sshd.service"],
            ["kernels", _] => &["linux-lts"],
            ["maintenance", _] => &["clean-package-cache"],
            ["dkms", _] => &[],
            ["locales", _] => &["de_DE.UTF-8"],
            ["users", "edit"] => &["hopper", "--full-name", "Grace Hopper"],
            ["users", _] => &["hopper"],
            ["groups", _] => &["makers"],
            ["boot", "set"] => &["timeout", "3"],
            ["boot", "param", _] => &["nowatchdog"],
            ["network", "drivers", _] => &["r8169"],
            ["tweaks", "dns"] => &["cloudflare"],
            ["tweaks", "wifi-backend"] => &["iwd"],
            ["tweaks", "hblock"] => &["on"],
            ["tweaks", "update-flag"] => &["skip-mirrorlist", "on"],
            ["merges", _] => &["/etc/pacman.conf.pacnew", "--take-new"],
            _ => panic!("{path:?} needs its arguments here"),
        };

        let typed = command(&[path, arguments].concat());
        assert!(queueable(&typed).is_ok(), "{path:?} is refused");
    }

    for (domain, words) in COMMANDS {
        assert!(
            queued::COMMANDS.iter().any(|path| words.starts_with(path)),
            "`{domain}`: {words:?} is not offered"
        );
    }
}

#[test]
fn what_the_window_runs_at_once_never_waits_in_the_queue() {
    for (what, words) in AT_ONCE {
        let typed = command(words);

        assert!(
            queueable(&typed).is_err(),
            "`{what}`: `queue add {}` is taken",
            words.join(" ")
        );
    }
}

#[test]
fn only_the_unit_file_states_of_a_service_wait_in_the_queue() {
    for queued in ["enable", "disable", "mask", "unmask"] {
        let typed = command(&["services", queued, "sshd.service"]);

        assert!(queueable(&typed).is_ok(), "`services {queued}` is refused");
    }

    for runs_now in ["start", "stop", "restart", "reload"] {
        let typed = command(&["services", runs_now, "sshd.service"]);

        assert_eq!(
            queueable(&typed).err(),
            Some(NotQueued::AtOnce),
            "`services {runs_now}` is queued"
        );
    }
}

#[test]
fn a_maintenance_repair_runs_at_once() {
    queueable(&command(&["maintenance", "run", "clean-package-cache"])).unwrap();
    assert_eq!(
        queueable(&command(&["maintenance", "run", "remote-full-fix"])).unwrap_err(),
        NotQueued::AtOnce
    );
}

#[test]
fn a_read_or_the_flags_of_a_change_run_now_are_refused() {
    assert_eq!(
        queueable(&command(&["apps", "list"])).unwrap_err(),
        NotQueued::Reads
    );
    assert_eq!(
        queueable(&command(&["apps", "install", "firefox", "--yes"])).unwrap_err(),
        NotQueued::Flag
    );
    assert_eq!(
        queueable(&command(&["queue", "apply"])).unwrap_err(),
        NotQueued::AtOnce
    );
}

/// Clearing the queue and setting a setting change something, only not the
/// system, so the refusal cannot say that nothing changes.
#[test]
fn a_command_that_changes_no_system_says_it_cannot_be_queued() {
    for argv in [
        &["queue", "clear"][..],
        &["settings", "set", "aur", "on"],
        &["apps", "list"],
    ] {
        let refused = queueable(&command(argv)).unwrap_err();

        assert_eq!(
            refused.words().0,
            "this command cannot be queued, the queue holds changes to the system alone",
            "{argv:?}"
        );
    }
}

#[test]
fn wiping_a_home_or_stopping_what_the_session_needs_wants_the_name_typed() {
    let wipe = command(&["users", "remove", "guest", "--delete-home"]);
    let keep = command(&["users", "remove", "guest"]);
    let mask = command(&["services", "mask", "dbus.service"]);
    let disable = command(&["services", "disable", "dbus.service"]);
    let enable = command(&["services", "enable", "dbus.service"]);
    let system = Snapshot::default();

    assert_eq!(
        queueable(&wipe).unwrap().typed(&system),
        Some(Typed::removal("guest"))
    );
    assert_eq!(queueable(&keep).unwrap().typed(&system), None);

    for change in [&mask, &disable] {
        let session = queueable(change).unwrap().typed(&system).unwrap();
        assert_eq!(session.name, "dbus.service");
        assert!(
            session
                .risk
                .starts_with("The session lives on dbus.service"),
            "{session:?}"
        );
    }

    assert_eq!(queueable(&enable).unwrap().typed(&system), None);
}

/// Such a disable at most takes a queued enable back.
#[test]
fn disabling_what_does_not_start_at_boot_wants_no_name() {
    let disable = command(&["services", "disable", "dbus.service"]);
    let mut system = Snapshot::default();

    system.insert(EnabledUnits::default());
    assert_eq!(queueable(&disable).unwrap().typed(&system), None);

    system.insert(EnabledUnits(
        [toolbox_plan::UnitName::new("dbus.service").unwrap()].into(),
    ));
    assert!(queueable(&disable).unwrap().typed(&system).is_some());
}

/// `queue add` leaves out a package that is as asked already, and says so
/// as `packages install` and `packages remove` do.
#[test]
fn a_package_that_is_as_asked_already_is_named_as_left_out() {
    let mut system = Snapshot::default();
    system.insert(toolbox_state::parts::InstalledPackages(
        [toolbox_plan::PackageName::new("gimp").unwrap()].into(),
    ));

    let remove = command(&["packages", "remove", "inkscape", "gimp"]);
    let install = command(&["packages", "install", "inkscape", "gimp"]);
    let aur = command(&["packages", "install", "--aur", "inkscape", "gimp"]);

    assert_eq!(
        queueable(&remove)
            .unwrap()
            .left_out(&system, &ChangeSet::default()),
        ["`inkscape` is not installed, it is left out"]
    );

    for typed in [install, aur] {
        assert_eq!(
            queueable(&typed)
                .unwrap()
                .left_out(&system, &ChangeSet::default()),
            ["`gimp` is installed, it is left out"]
        );
    }
}
