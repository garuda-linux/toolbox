use std::path::PathBuf;

use toolbox_plan::procedure::Quoted;
use toolbox_plan::{UnitName, UnitScope};

use crate::change::{Refused, started};

/// Says that a deleted unit file left `links` behind. systemd names no such
/// unit, so nothing here can switch it off, and a file put back would start
/// with them.
pub(super) fn dead_link(scope: UnitScope, unit: &UnitName, links: &[PathBuf]) -> Option<Refused> {
    if links.is_empty() {
        return None;
    }

    let left = format!(
        "{unit} has no unit file any more, but the link that started it {} is still there",
        started(scope)
    );

    let commands = links.iter().map(|link| {
        let rm = if link.starts_with("/etc") {
            "sudo rm"
        } else {
            "rm"
        };

        format!("remove it with: {rm} {}", Quoted(&link.to_string_lossy()))
    });

    let message: Vec<String> = core::iter::once(left).chain(commands).collect();
    Some(Refused::Rule(message.join("\n")))
}
