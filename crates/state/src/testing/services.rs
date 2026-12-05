//! Unit files of the Garuda distrobox image, which `services` reads the
//! description of.

/// `/usr/lib/systemd/system/sshd.service` of openssh 10.6p2-1.
pub const IMAGE_SSHD_SERVICE: &str = include_str!("../services/fixtures/image/sshd.service");
