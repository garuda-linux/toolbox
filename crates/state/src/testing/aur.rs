pub mod order;

use crate::aur::{AurRoute, RouteKind};

/// The helper refuses this user's build folder, so builds take paru's way.
pub const fn refused_route() -> AurRoute {
    AurRoute::Refused(RouteKind::Linked)
}
