use super::{DeviceKind, pci_devices, usb_devices};
use crate::testing::network::{BARE_METAL_LSPCI_NN, BARE_METAL_LSUSB};

/// The capture alone: the RTL8153 by its name and the Foxconn device by
/// `Wireless_Device`.
const LAPTOP_USB: [DeviceKind; 2] = [DeviceKind::Ethernet, DeviceKind::Wireless];
/// The capture alone: the Realtek port and the `MediaTek` card.
const LAPTOP_PCI: [DeviceKind; 2] = [DeviceKind::Ethernet, DeviceKind::Wireless];

/// The captured listing with `line` appended.
fn with(listing: &str, line: &str) -> String {
    format!("{listing}{line}\n")
}

fn usb_kinds(listing: &str) -> Vec<DeviceKind> {
    usb_devices(listing, &[])
        .into_iter()
        .map(|device| device.kind)
        .collect()
}

fn pci_kinds(listing: &str) -> Vec<DeviceKind> {
    pci_devices(listing)
        .into_iter()
        .map(|device| device.kind)
        .collect()
}

#[test]
fn a_wireless_receiver_is_no_network_device() {
    // Appended: the ROCCAT mouse's line, its name a wireless receiver.
    let listing = with(
        BARE_METAL_LSUSB,
        "Bus 001 Device 014: ID 1e7d:2c8b ROCCAT Wireless Receiver",
    );

    assert_eq!(usb_kinds(&listing), LAPTOP_USB);
}

#[test]
fn a_usb_adapter_named_for_wifi_is_wireless() {
    // Appended: the RTL8153's line, its name an 802.11ac WLAN adapter.
    let listing = with(
        BARE_METAL_LSUSB,
        "Bus 002 Device 008: ID 0bda:8812 Realtek Semiconductor Corp. RTL8812AU 802.11ac WLAN Adapter",
    );

    assert_eq!(
        usb_kinds(&listing),
        [
            DeviceKind::Ethernet,
            DeviceKind::Wireless,
            DeviceKind::Wireless
        ]
    );
}

#[test]
fn a_usb_device_named_bluetooth_is_bluetooth() {
    // Appended: the Foxconn line, its name a Bluetooth adapter.
    let listing = with(
        BARE_METAL_LSUSB,
        "Bus 003 Device 004: ID 0489:e0f7 Foxconn / Hon Hai Bluetooth Adapter",
    );

    assert_eq!(
        usb_kinds(&listing),
        [
            DeviceKind::Ethernet,
            DeviceKind::Wireless,
            DeviceKind::Bluetooth
        ]
    );
}

#[test]
fn a_pci_bluetooth_controller_is_bluetooth() {
    // Appended: the MT7922 line at a free slot with the Bluetooth class.
    let listing = with(
        BARE_METAL_LSPCI_NN,
        "05:00.0 Bluetooth [0d11]: MEDIATEK Corp. MT7922 Bluetooth [14c3:0616]",
    );

    assert_eq!(
        pci_kinds(&listing),
        [
            DeviceKind::Ethernet,
            DeviceKind::Wireless,
            DeviceKind::Bluetooth
        ]
    );
}

#[test]
fn a_pci_wireless_controller_is_wireless() {
    // Appended: the MT7922 line at a free slot with the class of other
    // wireless controllers.
    let listing = with(
        BARE_METAL_LSPCI_NN,
        "05:00.0 Wireless controller [0d80]: MEDIATEK Corp. MT7922 Wireless [14c3:0616]",
    );

    assert_eq!(
        pci_kinds(&listing),
        [
            DeviceKind::Ethernet,
            DeviceKind::Wireless,
            DeviceKind::Wireless
        ]
    );
}

#[test]
fn the_capture_alone_has_its_two_devices_on_each_bus() {
    assert_eq!(usb_kinds(BARE_METAL_LSUSB), LAPTOP_USB);
    assert_eq!(pci_kinds(BARE_METAL_LSPCI_NN), LAPTOP_PCI);
}
