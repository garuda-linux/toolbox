#[cfg(test)]
mod tests;

use core::convert::Infallible;
use core::str::FromStr;

/// Desktops whose look is in `kdeglobals`.
const KDE: [&str; 2] = ["kde", "lxqt"];
/// Desktops whose look is in GTK's files.
const GTK: [&str; 5] = ["gnome", "x-cinnamon", "cinnamon", "xfce", "budgie"];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Family {
    /// `kdeglobals`.
    Kde,
    /// `gtk.css` and `settings.ini`.
    Gtk,
    /// The portal alone, over the fallback palette.
    #[default]
    Other,
}

/// From `XDG_CURRENT_DESKTOP`, a colon separated list, most specific first,
/// such as `ubuntu:GNOME`. The first known name decides, and a desktop
/// without one is [`Family::Other`].
impl FromStr for Family {
    type Err = Infallible;

    fn from_str(value: &str) -> Result<Self, Infallible> {
        let named =
            |names: &[&str], name: &str| names.iter().any(|known| known.eq_ignore_ascii_case(name));

        let family = value.split(':').find_map(|name| {
            if named(&KDE, name) {
                Some(Self::Kde)
            } else if named(&GTK, name) {
                Some(Self::Gtk)
            } else {
                None
            }
        });

        Ok(family.unwrap_or(Self::Other))
    }
}
