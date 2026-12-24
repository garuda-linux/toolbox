use std::fs;
use std::path::Path;

use toolbox_state::network::hardware::{
    DeviceKind, UsbInterface, copy_text, pci_devices, usb_devices,
};
use toolbox_system::testing::network::BARE_METAL_SYS_BUS_USB_DEVICES;

/// A bare-metal laptop: a Realtek Ethernet port and a `MediaTek` MT7922 Wi-Fi
/// card, the MT7922's Bluetooth on USB as a Foxconn device.
const LAPTOP_LSPCI: &str = toolbox_system::testing::network::BARE_METAL_LSPCI_NN;
const LAPTOP_LSUSB: &str = toolbox_system::testing::network::BARE_METAL_LSUSB;
/// The Lima VM, with one virtio network device and no USB device but
/// the root hubs.
const LIMA_LSPCI: &str = toolbox_system::testing::network::LSPCI_NN;
const LIMA_LSUSB: &str = toolbox_system::testing::network::LSUSB_STDOUT;

/// A file of the laptop's `/sys/bus/usb/devices` capture.
fn sysfs(file: &str) -> String {
    fs::read_to_string(Path::new(BARE_METAL_SYS_BUS_USB_DEVICES).join(file)).unwrap()
}

/// The first interface of the captured USB device `device`.
fn first_interface(device: &str) -> UsbInterface {
    let class = [
        sysfs(&format!("{device}:1.0/bInterfaceClass")),
        sysfs(&format!("{device}:1.0/bInterfaceSubClass")),
        sysfs(&format!("{device}:1.0/bInterfaceProtocol")),
    ];

    UsbInterface::from_sysfs(
        &sysfs(&format!("{device}/idVendor")),
        &sysfs(&format!("{device}/idProduct")),
        class.each_ref().map(String::as_str),
    )
    .unwrap()
}

/// The first interface of the Foxconn device `3-2`.
fn laptop_bluetooth() -> UsbInterface {
    first_interface("3-2")
}

/// The first interface of the RTL8153 `2-1.4.4`, vendor specific.
fn laptop_ethernet() -> UsbInterface {
    first_interface("2-1.4.4")
}

#[test]
fn pci_devices_are_kinded_by_class_code() {
    let found: Vec<(DeviceKind, String)> = pci_devices(LAPTOP_LSPCI)
        .into_iter()
        .map(|device| (device.kind, device.description.to_string()))
        .collect();

    assert_eq!(
        found,
        [
            (
                DeviceKind::Ethernet,
                "Realtek Semiconductor Co., Ltd. RTL8111/8168/8211/8411 PCI Express Gigabit \
                 Ethernet Controller [10ec:8168] (rev 15)"
                    .to_owned()
            ),
            (
                DeviceKind::Wireless,
                "MEDIATEK Corp. MT7922 802.11ax PCI Express Wireless Network Adapter [14c3:0616]"
                    .to_owned()
            ),
        ]
    );

    let lima: Vec<_> = pci_devices(LIMA_LSPCI)
        .into_iter()
        .map(|device| (device.kind, device.description.to_string()))
        .collect();

    assert_eq!(
        lima,
        [(
            DeviceKind::Ethernet,
            "Red Hat, Inc. Virtio network device [1af4:1000]".to_owned()
        )]
    );
}

/// The Foxconn device is the MT7922's Bluetooth, which only its
/// interface class tells.
#[test]
fn a_bluetooth_interface_makes_a_usb_device_bluetooth() {
    let found: Vec<(DeviceKind, String)> =
        usb_devices(LAPTOP_LSUSB, &[laptop_ethernet(), laptop_bluetooth()])
            .into_iter()
            .map(|device| (device.kind, device.description.to_string()))
            .collect();

    assert_eq!(
        found,
        [
            (
                DeviceKind::Ethernet,
                "Realtek Semiconductor Corp. RTL8153 Gigabit Ethernet Adapter".to_owned()
            ),
            (
                DeviceKind::Bluetooth,
                "Foxconn / Hon Hai Wireless_Device".to_owned()
            ),
        ]
    );
    assert_eq!(usb_devices(LIMA_LSUSB, &[]), []);
}

#[test]
fn sysfs_values_that_are_no_hex_numbers_are_refused() {
    let vendor = sysfs("3-2/idVendor");
    let product = sysfs("3-2/idProduct");
    let class = sysfs("3-2:1.0/bInterfaceClass");
    let rest = [
        sysfs("3-2:1.0/bInterfaceSubClass"),
        sysfs("3-2:1.0/bInterfaceProtocol"),
    ];

    // Edit: the vendor of the capture emptied, then its class made `zz`.
    assert!(UsbInterface::from_sysfs("", &product, [&class, &rest[0], &rest[1]]).is_none());
    assert!(UsbInterface::from_sysfs(&vendor, &product, ["zz\n", &rest[0], &rest[1]]).is_none());
}

/// The laptop's Realtek and Foxconn names with a right-to-left override
/// (U+202E) and a zero-width space (U+200B) in each. The devices must come
/// out as the clean capture gives them, in the name and in the copied line.
#[test]
fn hidden_characters_in_a_device_name_do_not_come_out() {
    let pci = LAPTOP_LSPCI.replacen("Realtek", "Real\u{202e}te\u{200b}k", 1);
    let usb = LAPTOP_LSUSB.replacen("Foxconn", "Fox\u{202e}conn\u{200b}", 1);
    assert_ne!(pci, LAPTOP_LSPCI, "the capture has no Realtek");
    assert_ne!(usb, LAPTOP_LSUSB, "the capture has no Foxconn");

    let bluetooth = [laptop_bluetooth()];

    assert_eq!(pci_devices(&pci), pci_devices(LAPTOP_LSPCI));
    assert_eq!(
        usb_devices(&usb, &bluetooth),
        usb_devices(LAPTOP_LSUSB, &bluetooth)
    );
    assert_eq!(
        copy_text(&pci_devices(&pci)),
        copy_text(&pci_devices(LAPTOP_LSPCI))
    );
}
