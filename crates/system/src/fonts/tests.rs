use super::names_nerd_font;

/// `fc-list : family` on a bare-metal desktop with a Nerd Font installed.
const LISTED: &str = include_str!("fixtures/bare-metal/fc-list-family.stdout");

#[test]
fn a_listed_nerd_font_family_counts() {
    assert!(names_nerd_font(LISTED));
}

/// The capture without its Nerd Font lines.
#[test]
fn without_a_nerd_font_family_none_counts() {
    let without = LISTED
        .lines()
        .filter(|line| !line.contains("Nerd Font"))
        .collect::<Vec<_>>()
        .join("\n");

    assert!(!names_nerd_font(&without));
}
