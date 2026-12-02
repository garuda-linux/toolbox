//! The bare-metal laptop's device listings, which `network::hardware`
//! parses.

pub const BARE_METAL_LSPCI_NN: &str = include_str!("../network/fixtures/bare-metal/lspci-nn");
pub const BARE_METAL_LSUSB: &str = include_str!("../network/fixtures/bare-metal/lsusb");
