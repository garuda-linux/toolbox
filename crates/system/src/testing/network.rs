pub mod modules;

pub use toolbox_state::testing::network::{BARE_METAL_LSPCI_NN, BARE_METAL_LSUSB};
pub const LSPCI_NN: &str = include_str!("../network/fixtures/lspci-nn");
pub const LSUSB_STDOUT: &str = include_str!("../network/fixtures/lsusb.stdout");

/// The folder of the laptop's `/sys/bus/usb/devices` capture, read file by file.
pub const BARE_METAL_SYS_BUS_USB_DEVICES: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/src/network/fixtures/bare-metal/sys-bus-usb-devices"
);
