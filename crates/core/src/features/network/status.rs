use strum::VariantArray as _;
use toolbox_plan::{Plan, RootAction, TargetList, UnitName, UnitOperation};
use toolbox_state::network::{Radio, RadioKind, RadioSummary};
use toolbox_state::services::{ActiveState, FileState, UnitInfo};

/// The services of the Status tab, in the order it lists them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, strum::VariantArray)]
pub enum NetworkUnit {
    NetworkManager,
    Connman,
    Bluetooth,
    /// The location service desktops ask for the position. It starts on
    /// demand over D-Bus and has no enabled state of its own.
    Geoclue,
}

impl NetworkUnit {
    /// The name systemd lists the unit under.
    pub const fn unit(self) -> &'static str {
        match self {
            Self::NetworkManager => "NetworkManager.service",
            Self::Connman => "connman.service",
            Self::Bluetooth => "bluetooth.service",
            Self::Geoclue => "geoclue.service",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ServiceRow {
    pub unit: NetworkUnit,
    pub active: ActiveState,
    pub file_state: FileState,
}

/// What the tab says of a service, in the words of the Services page.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, strum::IntoStaticStr)]
#[serde(rename_all = "kebab-case")]
#[strum(serialize_all = "kebab-case")]
pub enum ServiceState {
    Running,
    Failed,
    Starting,
    Stopping,
    Reloading,
    CleaningUp,
    Refreshing,
    /// Stopped, and started when something asks for it.
    OnDemand,
    Stopped,
}

impl ServiceRow {
    pub const fn state(&self) -> ServiceState {
        match self.active {
            ActiveState::Active => ServiceState::Running,
            ActiveState::Failed => ServiceState::Failed,
            ActiveState::Activating => ServiceState::Starting,
            ActiveState::Deactivating => ServiceState::Stopping,
            ActiveState::Reloading => ServiceState::Reloading,
            ActiveState::Maintenance => ServiceState::CleaningUp,
            ActiveState::Refreshing => ServiceState::Refreshing,
            ActiveState::Inactive | ActiveState::Other => {
                if matches!(self.file_state, FileState::Static) {
                    ServiceState::OnDemand
                } else {
                    ServiceState::Stopped
                }
            }
        }
    }
}

/// `None` without a radio of the kind.
pub fn radio_summary(radios: &[Radio], kind: RadioKind) -> Option<RadioSummary> {
    let mut of_kind = radios.iter().filter(|radio| radio.kind == Some(kind));
    let first = of_kind.next()?;

    Some(of_kind.fold(
        RadioSummary {
            blocked: first.soft || first.hard,
            hard: first.hard,
        },
        |summary, radio| RadioSummary {
            blocked: summary.blocked && (radio.soft || radio.hard),
            hard: summary.hard || radio.hard,
        },
    ))
}

/// On when the machine has a Wi-Fi or Bluetooth radio and every one of
/// them is blocked.
pub fn flight_mode(radios: &[Radio]) -> bool {
    let mut shown = radios
        .iter()
        .filter(|radio| radio.kind.is_some())
        .peekable();

    shown.peek().is_some() && shown.all(|radio| radio.soft || radio.hard)
}

/// The installed ones of [`NetworkUnit::VARIANTS`] as systemd lists them. A
/// unit systemd does not list, or lists without a unit file, is not
/// installed and left out.
pub fn service_rows(units: &[UnitInfo]) -> Vec<ServiceRow> {
    NetworkUnit::VARIANTS
        .iter()
        .copied()
        .filter_map(|network| {
            let unit = units.iter().find(|unit| {
                unit.name.as_str() == network.unit() && unit.file_state != FileState::Unknown
            })?;

            Some(ServiceRow {
                unit: network,
                active: unit.active,
                file_state: unit.file_state,
            })
        })
        .collect()
}

/// Starts a service at once in the Console. `None` for the location
/// service: the Services page starts that one.
#[must_use = "a plan does nothing until it is run"]
pub fn plan_start(unit: NetworkUnit) -> Option<Plan> {
    if unit == NetworkUnit::Geoclue {
        return None;
    }

    let service = UnitName::new(unit.unit()).ok()?;

    Some(Plan::root(RootAction::ControlUnits {
        operation: UnitOperation::Start,
        units: TargetList::one(service),
    }))
}
