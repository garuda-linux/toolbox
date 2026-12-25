# The Network page: the connection and the radios, the drivers, the
# network hardware and two connection tests.

page-network-subtitle = Your connection, Wi-Fi and Bluetooth, network drivers and connection tests.
network-tabs = Network tabs
network-tab-status = Status
network-tab-drivers = Drivers
network-tab-hardware = Hardware
network-tab-tools = Tools

network-connection = Connection
network-internet = Internet
network-internet-full = Connected
network-internet-limited = Network only, no internet
network-internet-portal = A login page is in the way
network-internet-none = Not connected
network-internet-unknown = Unknown
network-internet-checking = Checking…
network-router = Router
network-interface = Interface
network-reading = Reading…
network-none = None
network-not-known = Not known
network-radio-unknown = State not known
network-address = Public address
network-address-asking = Asking…
network-address-failed = Could not be read
network-address-show = Show Public Address
network-address-again = Try Again
network-address-copy = Copy Public Address
network-address-hide = Hide
network-address-note = geoip.kde.org tells you the address your computer has on the internet. It is asked only when you click the button, and the answer is not saved.
network-interfaces-unread = The network interfaces of this system could not be read.

network-radios = Radios
network-wifi = Wi-Fi
network-wifi-missing = No Wi-Fi adapter found
network-bluetooth = Bluetooth
network-bluetooth-missing = No Bluetooth adapter found
network-flight = Airplane mode
network-flight-missing = No radio to switch off
network-radio-hard = Switched off by a key or switch of the computer
network-radio-denied = This session is not allowed to switch radios. Log in at the computer itself, or ask an administrator.
network-radio-missing = The radios cannot be switched here, because the device /dev/rfkill is missing. This is normal in a container.
network-radio-failed = The radio could not be switched. The log of Garuda Toolbox has the reason.
network-radios-unread = The radios of this system could not be read.

network-services = Services
network-services-reading = Reading the services…
network-services-unknown = systemd is not reachable, so the state of the services is not known.
network-service-NetworkManager-service = NetworkManager
network-service-connman-service = ConnMan
network-service-bluetooth-service = Bluetooth
network-service-geoclue-service = Location service (GeoClue)
network-service-running = Running
network-service-failed = Failed
network-service-starting = Starting
network-service-stopping = Stopping
network-service-reloading = Reloading
network-service-cleaning = Cleaning up
network-service-refreshing = Refreshing
network-service-on-demand = Starts on demand
network-service-stopped = Stopped
network-service-start = Start

network-drivers-search = Search drivers
network-drivers-list = Drivers
network-drivers-state = State
network-drivers-all = All
network-drivers-kind = Kind
network-driver-loaded = Loaded
network-driver-blacklisted = Blacklisted
network-driver-available = Available
network-driver-loaded-blacklisted = Loaded, blacklisted
network-kind-ethernet = Ethernet
network-kind-wireless = Wireless
network-kind-bluetooth = Bluetooth
network-kind-other = Other
network-drivers-count = Showing { $shown } of { $count } drivers
network-drivers-reading = Reading the drivers…
network-drivers-unreadable = The drivers of this system could not be read
network-drivers-none = No network drivers found
network-drivers-none-detail = The modules of the running kernel are not on the disk. After a kernel update, restart the computer first.
network-drivers-no-match = No driver matches
network-drivers-clear = Clear Filters
network-driver-other-files = Blacklisted by { $files }. Garuda Toolbox does not change that file.
network-driver-queued-on = Queued: add to the blacklist
network-driver-queued-off = Queued: remove from the blacklist
network-driver-load = Load
network-driver-unload = Unload
network-driver-unload-ask = Unload…
network-driver-unload-title = Unload { $module }?
network-driver-unload-question = Every device { $module } runs stops at once. When it runs your network card, the connection drops until you load it again.
network-driver-unload-keep = Keep It Loaded
network-driver-blacklist = Queue Blacklist
network-driver-allow = Queue Removal from Blacklist
network-driver-unqueue = Unqueue
# Why a blacklist click was not queued.
network-refused-other-file = { $name }: another driver settings file (in modprobe.d) blacklists this driver. Garuda Toolbox only changes its own file.
network-refused-not-listed = { $name } is not a network driver of this system.
network-refused-unavailable = The drivers of this system could not be read.

network-hardware-intro = Network devices as lspci and lsusb list them.
network-hardware-copy-all = Copy All
network-hardware-copy-line = Copy This Line
network-hardware-reading = Reading the devices…
network-hardware-unreadable = No network devices could be listed
network-hardware-none = No network devices found
network-hardware-pci-missing = PCI devices are not listed: lspci is not installed (package pciutils).
network-hardware-pci-failed = PCI devices are not listed: lspci failed.
network-hardware-usb-missing = USB devices are not listed: lsusb is not installed (package usbutils).
network-hardware-usb-failed = USB devices are not listed: lsusb failed.
network-hardware-queue-pciutils = Queue pciutils
network-hardware-unqueue-pciutils = Unqueue pciutils

network-tests = Connection Tests
network-tests-detail = Both tests run with your own rights and show their output in the Console.
network-host = Host
network-host-problem = Enter a host name or an IP address, for example garudalinux.org.
network-pings = Number of pings
network-timeout = Timeout
# What a screen reader says for the field, as it does not hear the painted unit.
network-timeout-name = Timeout in seconds
network-timeout-unit = s
network-hops = Maximum hops (for traceroute)
network-ping = Run Ping
network-traceroute = Run Traceroute
network-traceroute-missing = Traceroute needs the package traceroute, which is not installed.
# After a test ran in the Console, under its buttons.
network-ping-finished = Ping finished. Its output is in the Console.
network-ping-failed = Ping ended with an error. The Console shows why.
network-ping-stopped = Ping was stopped. Its output so far is in the Console.
network-traceroute-finished = Traceroute finished. Its output is in the Console.
network-traceroute-failed = Traceroute ended with an error. The Console shows why.
network-traceroute-stopped = Traceroute was stopped. Its output so far is in the Console.
network-hotspot = Wi-Fi Hotspot
network-hotspot-detail = Share this computer's connection with other devices. The hotspot tool opens in its own window.
network-hotspot-queued-detail = Share this computer's connection with other devices. This needs the package linux-wifi-hotspot, which is installed when you apply the queue.
network-hotspot-open = Open Hotspot
network-hotspot-queue = Queue Hotspot Tool
network-hotspot-unqueue = Unqueue
network-hotspot-unknown = The installed packages could not be read, so it is not known whether the hotspot tool is installed. Click Read Again to try again.
# $reason is the system's own words.

# The interface cards: one per activated Ethernet or Wi-Fi device.
network-card-ipv4 = IPv4
network-card-ipv6 = IPv6
network-card-dns = DNS
network-card-mac = MAC
network-card-speed = Speed
network-card-ssid = SSID
network-card-signal = Signal
network-speed = { $mbps } Mb/s
network-signal = { $word } ({ $percent } %)
network-signal-excellent = Excellent
network-signal-good = Good
network-signal-fair = Fair
network-signal-weak = Weak
