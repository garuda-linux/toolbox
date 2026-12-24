//! Unit files of the Garuda distrobox image, which `services` reads the
//! description of, and units as systemd lists them.

#![expect(
    clippy::unwrap_used,
    clippy::missing_panics_doc,
    reason = "fixtures for tests, built from names that always parse"
)]

use toolbox_plan::UnitName;

use crate::services::{ActiveState, FileState, Reload, UnitInfo};

/// `/usr/lib/systemd/system/sshd.service` of openssh 10.6p2-1.
pub const IMAGE_SSHD_SERVICE: &str = include_str!("../services/fixtures/image/sshd.service");

pub fn unit(name: &str, active: ActiveState, file_state: FileState) -> UnitInfo {
    UnitInfo {
        name: UnitName::new(name).unwrap(),
        description: toolbox_text::plain(""),
        active,
        sub_state: String::new(),
        file_state,
        reload: Reload::Unknown,
        file: None,
    }
}
