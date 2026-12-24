use toolbox_plan::PlymouthTheme;
use toolbox_state::boot::PlymouthState;

use super::super::show::{text, view};
use super::grub;
use crate::out::{OutputSettings, paint};

fn fact<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    text.lines()
        .find_map(|line| line.trim_start().strip_prefix(name))
        .map(str::trim)
}

/// The Mokka file names no picture, and the snapshot has no Plymouth.
#[test]
fn a_setting_without_a_value_shows_none() {
    let shown = text(paint(OutputSettings::default()), &view(&grub()).unwrap());

    assert_eq!(fact(&shown, "background"), Some("none"), "{shown}");
    assert_eq!(
        fact(&shown, "theme"),
        Some("/usr/share/grub/themes/catppuccin-mocha/theme.txt")
    );
    assert_eq!(fact(&shown, "plymouth"), Some("none"), "{shown}");
}

#[test]
fn the_plymouth_theme_shows_on_grub_too() {
    let mut snapshot = grub();
    snapshot.insert(PlymouthState {
        themes: Vec::new(),
        current: PlymouthTheme::new("dr460nized").ok(),
    });

    let view = view(&snapshot).unwrap();
    let shown = text(paint(OutputSettings::default()), &view);

    assert_eq!(fact(&shown, "plymouth"), Some("dr460nized"), "{shown}");
    assert_eq!(
        serde_json::to_value(&view).unwrap()["plymouth"],
        "dr460nized"
    );
}
