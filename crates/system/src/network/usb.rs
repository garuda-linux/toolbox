//! The interfaces of the USB devices in `/sys/bus/usb/devices`, where an
//! interface is the entry `<device>:<configuration>.<interface>` next to
//! the entry of its device.

use std::path::Path;

use toolbox_state::network::UsbInterface;

use crate::error::ProbeError;
use crate::files;

const USB_DEVICES: &str = "sys/bus/usb/devices";

/// Empty when the folder cannot be read: the devices are then kinded by
/// their names alone. An entry with a file missing is left out.
pub fn interfaces(root: &Path) -> Vec<UsbInterface> {
    let folder = root.join(USB_DEVICES);
    let entries = files::entries(&folder).unwrap_or_else(|error| {
        if matches!(error, ProbeError::Failed(_)) {
            tracing::warn!("USB devices are kinded by their names: {error}");
        }

        Vec::new()
    });

    entries
        .into_iter()
        .filter_map(|entry| {
            let name = entry.file_name();
            let interface = name.to_str()?;
            let (device, _) = interface.split_once(':')?;
            let read = |item: &str, file: &str| {
                let path = folder.join(item).join(file);
                files::present(&path, files::read_lossy(&path))
            };

            UsbInterface::from_sysfs(
                &read(device, "idVendor")?,
                &read(device, "idProduct")?,
                [
                    &read(interface, "bInterfaceClass")?,
                    &read(interface, "bInterfaceSubClass")?,
                    &read(interface, "bInterfaceProtocol")?,
                ],
            )
        })
        .collect()
}
