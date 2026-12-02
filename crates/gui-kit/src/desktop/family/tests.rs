use super::Family;

fn family(value: &str) -> Family {
    let Ok(family) = value.parse();
    family
}

#[test]
fn kde_and_lxqt_read_kdeglobals() {
    assert_eq!(family("KDE"), Family::Kde);
    assert_eq!(family("LXQt"), Family::Kde);
}

#[test]
fn gtk_desktops_read_gtk_files() {
    for desktop in [
        "GNOME",
        "ubuntu:GNOME",
        "X-Cinnamon",
        "XFCE",
        "Budgie:GNOME",
    ] {
        assert_eq!(family(desktop), Family::Gtk, "{desktop}");
    }
}

#[test]
fn names_match_without_case() {
    assert_eq!(family("kde"), Family::Kde);
    assert_eq!(family("gnome"), Family::Gtk);
}

#[test]
fn other_desktops_use_only_the_portal() {
    for desktop in ["Hyprland", "sway", "", "niri"] {
        assert_eq!(family(desktop), Family::Other, "{desktop}");
    }
}
