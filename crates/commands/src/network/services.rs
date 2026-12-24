//! The services block of `network show`: `NetworkManager`, `ConnMan`,
//! Bluetooth and `GeoClue` as the Status tab lists them.

use std::borrow::Cow;

use serde::Serialize;
use toolbox_cli::output::{Mark, Row};
use toolbox_core::features::network::{ServiceState, service_rows};
use toolbox_state::services::UnitInfo;

use crate::out::Listing;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct ServiceView {
    pub id: &'static str,
    pub state: ServiceState,
}

/// The installed ones among `units`, in the tab's order.
pub fn service_views(units: &[UnitInfo]) -> Vec<ServiceView> {
    service_rows(units)
        .iter()
        .map(|row| ServiceView {
            id: row.unit.unit(),
            state: row.state(),
        })
        .collect()
}

pub fn service_listing(views: &[ServiceView]) -> Listing<'static> {
    let running = views
        .iter()
        .filter(|view| view.state == ServiceState::Running)
        .count();

    let rows = views
        .iter()
        .map(|view| {
            let mark = match view.state {
                ServiceState::Running => Mark::On,
                ServiceState::Failed => Mark::Problem,
                ServiceState::Stopped => Mark::Off,
                ServiceState::Starting
                | ServiceState::Stopping
                | ServiceState::Reloading
                | ServiceState::CleaningUp
                | ServiceState::Refreshing
                | ServiceState::OnDemand => Mark::Blank,
            };

            let words = <&str>::from(view.state).replace('-', " ");
            Row::new(mark, [Cow::Borrowed(view.id), Cow::Owned(words)])
        })
        .collect();

    Listing {
        title: "Services",
        summary: Some(format!("{running} running")),
        head: &[],
        rows,
        hint: None,
    }
}
