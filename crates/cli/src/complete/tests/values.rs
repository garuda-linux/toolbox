use toolbox_plan::UnitScope;

use super::super::nested::actions;
use super::super::{Masking, Names, PLACES, pictures, wanted};
use super::completed;

fn words(line: &[&str]) -> Vec<String> {
    line.iter().map(|word| (*word).to_owned()).collect()
}

#[test]
fn boot_set_offers_themes_and_pictures() {
    for (key, names) in [
        ("plymouth", Names::PlymouthThemes),
        ("background", Names::Pictures),
        ("theme", Names::Pictures),
    ] {
        assert_eq!(
            wanted(Names::BootValues, &words(&["boot", "set", key, ""])),
            Some(names),
            "{key}"
        );
    }
}

#[test]
fn a_picture_may_be_none_or_a_file() {
    assert_eq!(pictures("no"), ["none"]);

    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("garuda.png"), "").unwrap();
    let typed = format!("{}/gar", dir.path().display());

    assert_eq!(
        pictures(&typed),
        [format!("{}/garuda.png", dir.path().display())]
    );
}

#[test]
fn update_check_offers_never_and_the_aur_on_or_off() {
    assert_eq!(
        wanted(
            Names::SettingValues,
            &words(&["settings", "set", "update-check", ""])
        ),
        Some(Names::UpdateCheckWords)
    );
    assert_eq!(
        wanted(
            Names::SettingValues,
            &words(&["settings", "set", "aur", ""])
        ),
        Some(Names::OnOff)
    );
}

#[test]
fn disable_and_remove_offer_what_is_there_to_take_away() {
    assert_eq!(
        completed(&["garuda-toolbox", "locales", "disable", "de"]),
        ["de_DE.UTF-8"]
    );
    assert_eq!(
        completed(&["garuda-toolbox", "apps", "remove", "f"]),
        ["firefox"]
    );
}

#[test]
fn only_the_diagnostics_page_offers_its_reports_as_actions() {
    let page = words(&["garuda-toolbox", "--page", "diagnostics", "--action", "in"]);
    let joined = words(&["garuda-toolbox", "--page=diagnostics", "--action", "in"]);
    let other = words(&["garuda-toolbox", "--page", "kernels", "--action", ""]);

    assert_eq!(actions(&page), ["inxi"]);
    assert_eq!(actions(&joined), ["inxi"]);
    assert_eq!(actions(&other), Vec::<String>::new());
}
#[test]
fn a_command_offers_only_what_it_can_act_on() {
    let names_at = |path: &[&str]| {
        PLACES
            .iter()
            .find(|(place, _, _)| *place == path)
            .map(|&(_, _, names)| names)
    };

    assert_eq!(
        names_at(&["locales", "system"]),
        Some(Names::EnabledLocales)
    );
    for verb in ["enable", "disable", "start", "restart"] {
        assert_eq!(
            names_at(&["services", verb]),
            Some(Names::Services(UnitScope::System, Masking::Unmasked)),
            "{verb}"
        );
    }

    assert_eq!(
        names_at(&["services", "unmask"]),
        Some(Names::Services(UnitScope::System, Masking::Masked))
    );
}
