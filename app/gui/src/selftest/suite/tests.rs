use std::fs;
use std::path::Path;

use strum::VariantArray as _;
use toolbox_services::i18n;

use super::{Needs, Suite, steps};
use crate::command::UiCommand;
use crate::page::PageId;
use crate::selftest::Step;

const fn suite_of(page: PageId) -> Suite {
    match page {
        PageId::Home => Suite::Home,
        PageId::Setup => Suite::Setup,
        PageId::Components => Suite::Components,
        PageId::Gaming => Suite::Gaming,
        PageId::Discover => Suite::Discover,
        PageId::Packages => Suite::Packages,
        PageId::Services => Suite::Services,
        PageId::SystemSettings => Suite::Tweaks,
        PageId::Kernels => Suite::Kernels,
        PageId::Locales => Suite::Locales,
        PageId::Users => Suite::Users,
        PageId::Configs => Suite::Configs,
        PageId::Network => Suite::Network,
        PageId::Boot => Suite::Boot,
        PageId::Maintenance => Suite::Maintenance,
        PageId::BootRepair => Suite::Bootrepair,
        PageId::Diagnostics => Suite::Diagnostics,
        PageId::Settings => Suite::Settings,
        PageId::Guide => Suite::Guide,
        PageId::About => Suite::About,
    }
}

#[test]
fn the_suite_of_every_page_opens_it() {
    for page in PageId::VARIANTS {
        let suite = suite_of(*page);
        let name = i18n::text_in(&i18n::FALLBACK, page.text_id());
        let keys = UiCommand::Navigate(*page).shortcut().map(|keys| Step::Key {
            modifiers: keys.modifiers,
            key: keys.logical_key,
        });

        let opens = suite.steps().iter().any(|step| {
            keys.as_ref() == Some(step)
                || matches!(step, Step::Click { role: _, label } if *label == name)
        });

        assert!(opens, "{suite:?} never opens {name}");
    }
}

/// The words between `before` and `after` in a file of the repository.
fn words(file: &str, before: &str, after: &str) -> Vec<String> {
    let repository = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let text = fs::read_to_string(repository.join(file)).unwrap();
    let (_, rest) = text.split_once(before).unwrap();
    let (list, _) = rest.split_once(after).unwrap();

    list.split([' ', ',', '|'])
        .filter(|word| !word.is_empty())
        .map(str::to_owned)
        .collect()
}

/// `all`, and each suite it leaves out whose need `met` has.
fn all_and(met: impl Fn(Needs) -> bool) -> Vec<&'static str> {
    let alone = Suite::VARIANTS
        .iter()
        .filter(|suite| suite.needs() != Needs::Nothing && met(suite.needs()))
        .map(|suite| <&str>::from(*suite));

    core::iter::once("all").chain(alone).collect()
}

#[test]
fn the_ci_runs_every_suite_but_those_that_need_systemd() {
    let run = words(".gitlab-ci.yml", "for suite in ", "; do");

    assert_eq!(
        run,
        all_and(|needs| !matches!(needs, Needs::Systemd | Needs::NetworkManager))
    );
}

#[test]
fn the_garuda_script_runs_every_suite_its_image_can() {
    let run = words("scripts/garuda-selftest.sh", "|| suites=(", ")");

    assert_eq!(run, all_and(|needs| needs != Needs::NetworkManager));
}

#[test]
fn the_scripts_name_only_suites_that_exist() {
    let live = words("scripts/selftest.sh", "flags=()\ncase $suite in\n", ")");
    let profiled = words("scripts/lima-profile.sh", "\nsuites=", "\n");

    for name in live.iter().chain(&profiled) {
        assert!(steps(name).is_some(), "{name}");
    }
}

#[test]
fn all_runs_every_suite_that_needs_nothing() {
    let all = steps("all").unwrap();
    for suite in Suite::VARIANTS {
        let own = suite.steps();
        let runs = all.windows(own.len()).any(|part| part == own);

        assert_eq!(runs, suite.needs() == Needs::Nothing, "{suite:?}");
    }
}

/// A suite that releases the queue holds it from the start.
#[test]
fn only_a_suite_that_needs_a_held_queue_releases_it() {
    for suite in Suite::VARIANTS {
        assert_eq!(
            suite.steps().contains(&Step::ReleaseQueue),
            suite.needs() == Needs::HeldQueue,
            "{suite:?}"
        );
    }
}

/// A step that never passes without what its suite needs.
#[test]
fn a_step_that_waits_for_a_need_is_in_a_suite_that_has_it() {
    for (suite, need, step) in [
        (
            Suite::PackagesArch,
            Needs::Pacman,
            Step::wait("Back to pacman"),
        ),
        // The chips stay off until systemd answers.
        (
            Suite::ServicesSystemd,
            Needs::Systemd,
            Step::button("Masked"),
        ),
        (
            Suite::ServicesSession,
            Needs::NetworkManager,
            Step::click_checkbox("Start NetworkManager.service at boot"),
        ),
    ] {
        assert_eq!(suite.needs(), need, "{suite:?}");
        assert!(suite.steps().contains(&step), "{suite:?}");
    }
}

#[test]
fn a_name_no_suite_has_is_none() {
    assert_eq!(steps("no-such-suite"), None);
}
