//! `busctl --json=short call ... ListUnits` and `ListUnitFiles` in the Lima VM.

use std::collections::BTreeSet;

use serde::de::DeserializeOwned;
use toolbox_state::services::UnitInfo;

use crate::systemd::unit_infos;

/// `busctl --json=short call ... ListUnits`, a `{"type", "data"}` envelope.
pub(crate) const LIST_UNITS_JSON: &str = include_str!("../systemd/fixtures/list-units.json");

/// `busctl --json=short call ... ListUnitFiles`, a `{"type", "data"}` envelope.
pub(crate) const LIST_UNIT_FILES_JSON: &str =
    include_str!("../systemd/fixtures/list-unit-files.json");

/// The Lima VM's units as the Services page lists them, through the
/// adapter's own reading of the two replies. Their files and the
/// links of enabled instances are not read.
///
/// # Errors
///
/// A capture that does not parse.
pub fn captured_unit_infos() -> Result<Vec<UnitInfo>, serde_json::Error> {
    Ok(unit_infos(
        rows(LIST_UNITS_JSON)?,
        rows(LIST_UNIT_FILES_JSON)?,
        &BTreeSet::new(),
        |_path| None,
    ))
}

/// A `busctl` reply is a `{"type", "data"}` envelope around one array.
fn rows<T>(json: &str) -> Result<T, serde_json::Error>
where
    T: DeserializeOwned,
{
    let mut envelope: serde_json::Value = serde_json::from_str(json)?;
    serde_json::from_value(
        envelope
            .pointer_mut("/data/0")
            .map(serde_json::Value::take)
            .unwrap_or_default(),
    )
}
