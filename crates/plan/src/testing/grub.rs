use crate::{KernelParameters, ParametersChange};

pub const INSTALLED_DEFAULT_GRUB: &str = include_str!("../grub/fixtures/installed/default-grub");
pub const INSTALLED_GRUB_CFG: &str = include_str!("../grub/fixtures/installed/grub.cfg");
pub const LIMA_DEFAULT_GRUB: &str = include_str!("../grub/fixtures/lima/default-grub");
pub const LIMA_GRUB_CFG: &str = include_str!("../grub/fixtures/lima/grub.cfg");

/// The change that adds `words` to a line.
///
/// # Panics
///
/// When `words` are no kernel parameters.
#[expect(
    clippy::unwrap_used,
    reason = "a test helper: words that are no parameters fail the test"
)]
pub fn adds(words: &str) -> ParametersChange {
    ParametersChange {
        add: KernelParameters::parse(words).unwrap(),
        remove: KernelParameters::default(),
    }
}
