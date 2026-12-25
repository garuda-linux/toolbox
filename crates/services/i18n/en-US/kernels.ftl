kernels-subtitle = Install and remove kernels. A new kernel appears in the boot menu at the next restart.
# $release is what `uname -r` prints.
kernels-running-release = Running kernel: { $release }
kernels-reading = Reading the kernels…
kernels-unavailable = Kernels are not available on this system: the package databases of pacman could not be read.
kernels-none = No kernels found. The repositories offer none: update the package databases on the Maintenance page.

kernels-installed = Installed
kernels-available = Available
kernels-count =
    { $count ->
        [one] 1 kernel
       *[other] { $count } kernels
    }

kernels-running = Running
kernels-default = Default
# $version and $repo name what the repository offers.
kernels-version = { $version } from { $repo }
kernels-version-local = { $version }, in no repository
kernels-version-installed = installed { $installed }
kernels-running-note = This kernel runs right now, so it stays. Restart with another kernel to remove it.

kernels-headers-missing = Headers missing
kernels-headers-queued = Queued: install headers
kernels-queued-with-headers = Queued: install with headers
kernels-queue-headers = Queue Headers
kernels-unqueue-headers = Don't Install Headers
kernels-modules = DKMS Modules

# $module and $version name one DKMS module.
kernels-module-installed = { $module } { $version }: installed
kernels-module-built = { $module } { $version }: built, not installed
kernels-module-broken = { $module } { $version }: broken
kernels-module-missing = { $module } { $version }: missing
kernels-module-queued = Queued: build { $module } { $version }
kernels-queue-builds = Queue Module Builds
kernels-unqueue-builds = Don't Build Modules

kernels-dkms-loading = Asking dkms for its modules…
kernels-dkms-unavailable = DKMS is not installed, so there are no driver modules to build.
kernels-dkms-failed = dkms could not list its modules.
kernels-dkms-ok = Every DKMS module is built for the kernels with headers.
kernels-headers-banner =
    { $count ->
        [one] One kernel lacks its headers, so DKMS cannot build modules for it.
       *[other] { $count } kernels lack their headers, so DKMS cannot build modules for them.
    }
kernels-builds-banner =
    { $count ->
        [one] One DKMS module is not built. DKMS builds extra drivers, such as those of NVIDIA or VirtualBox, for each kernel.
       *[other] { $count } DKMS modules are not built. DKMS builds extra drivers, such as those of NVIDIA or VirtualBox, for each kernel.
    }
# $name is the kernel whose removal is queued. GRUB_DEFAULT is the setting in /etc/default/grub and stays as written.
kernels-default-removed = { $name } is the default boot entry. Once it is removed, GRUB starts the first entry of the boot menu.
kernels-queue-all-headers = Queue All Headers
kernels-queue-all-builds = Queue All Builds

# Why a click was not queued. $name is the kernel's package name.
kernels-refusal-running = { $name } is the kernel that runs right now, so it stays installed.
kernels-refusal-running-unknown = The running kernel does not belong to an installed package, so no kernel can be removed. If you updated or removed that kernel, restart the computer first.
kernels-refusal-last-kernel = { $name } is the last installed kernel. Install another one before you remove it.
kernels-refusal-default-queued = The boot entry of { $name } is queued as the default. Take that change back first or choose another default entry on Boot Options.

# The link that opens Boot options with a kernel offered as the default.
kernels-set-default = Set as Default…
kernels-set-default-name = Set { $kernel } as the default boot entry
kernels-version-note = { $version } · { $note }
