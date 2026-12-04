//! The portal's settings as the look takes them. The portal itself is
//! `toolbox_system::LookPortal`.

use egui::Theme;
use toolbox_gui_kit::desktop::look::Portal;
use toolbox_system::{PortalSettings, Scheme};

/// A setting the portal lacks stays unset, and an accent outside the unit
/// range counts as unset too.
pub fn look(settings: PortalSettings) -> Portal {
    Portal {
        theme: settings.scheme.map(|scheme| match scheme {
            Scheme::Dark => Theme::Dark,
            Scheme::Light => Theme::Light,
        }),
        accent: settings
            .accent
            .and_then(|(red, green, blue)| Portal::accent_from_unit_rgb(red, green, blue)),
        animations: settings.animations,
    }
}
