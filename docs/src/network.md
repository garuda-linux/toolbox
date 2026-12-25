# Network

**Network** shows whether you are connected, turns Wi-Fi and Bluetooth on or
off, manages network drivers and tests a connection.

![The Network page with its Status tab](images/network.png)

## Check the connection

The **Status** tab shows the state of your connection under **Internet**:

| Text                           | Meaning                                                                                           |
| ------------------------------ | ------------------------------------------------------------------------------------------------- |
| **Connected**                  | You can reach the internet.                                                                       |
| **Network only, no internet**  | You are connected to a network, but it has no internet access.                                    |
| **A login page is in the way** | Open a browser and log in to the network, for example in a hotel.                                 |
| **Not connected**              | There is no network.                                                                              |
| **Unknown**                    | [NetworkManager](https://wiki.archlinux.org/title/NetworkManager) does not run or does not check. |

Below, a card for each connection shows its addresses, its DNS servers and the
Wi-Fi signal. The button beside an address copies it.

## Show your public address

Click **Show Public Address** to see the address that websites see.

> [!NOTE]
> This asks `geoip.kde.org`, a service of KDE, which sees your address. Nothing
> is sent unless you click the button.

## Turn Wi-Fi or Bluetooth on or off

Use the switches under **Radios**. **Airplane mode** turns off everything at
once. The change is made at once and needs no password.

If a switch is greyed out, the text beside it tells you why. For example, your
computer may have a key that turns off Wi-Fi, often with an airplane symbol.
Press it and try again.

## Start a network service

If **Services** shows a service as **Stopped**, click **Start**. To start it at
every boot, use [Services](services.md).

## Change a network driver

The **Drivers** tab lists the network
[drivers](https://wiki.archlinux.org/title/Kernel_module) of your system. You
only need it if your network card does not work.

![The Drivers tab with a loaded and an available driver](images/network-drivers.png)

**Load** and **Unload…** take effect at once, until the next restart.

> [!WARNING]
> If you unload the driver of the connection you are using, you lose the
> connection. Click **Load** or restart the computer to get it back.

To keep a driver from loading at every start, for example because it conflicts
with another one:

1. Choose **Queue Blacklist** in the **⋮** menu of the driver.
2. [Apply your changes](applying.md) and restart the computer.

**Queue Removal from Blacklist** in the same menu undoes it.

If the list is empty after an update, restart the computer.

## Find out which network card you have

The **Hardware** tab lists your network and Bluetooth devices. If you ask for
help in the forum, click **Copy All** and paste the list into your post.

## Test a connection

1. Open the **Tools** tab and enter a name or an address in **Host**, for
   example `garudalinux.org`.
2. Click **Run Ping** to see whether the computer answers, or **Run Traceroute**
   to see the way to it.

![The Tools tab with the connection tests and the Wi-Fi hotspot](images/network-tools.png)

The result shows in the [Console](console.md).

> [!TIP]
> If `9.9.9.9` answers but `garudalinux.org` does not, the problem is the name
> resolution. Try another [DNS server](system-settings.md#choose-a-dns-server).

## Share your connection over Wi-Fi

1. Click **Queue Hotspot Tool** on the **Tools** tab and [apply your
   changes](applying.md).
2. Click **Open Hotspot**.

The tool opens in its own window. See [Software access
point](https://wiki.archlinux.org/title/Software_access_point) in the ArchWiki
for the background.

## See also

- [System Tweaks](system-settings.md), for the DNS server and the Wi-Fi backend
- [Diagnostics](diagnostics.md)
- In the ArchWiki: [Network
  configuration](https://wiki.archlinux.org/title/Network_configuration),
  [Wireless](https://wiki.archlinux.org/title/Network_configuration/Wireless),
  [Bluetooth](https://wiki.archlinux.org/title/Bluetooth)
