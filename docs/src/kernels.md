# Kernels

The [kernel](https://wiki.archlinux.org/title/Kernel) is the core of the system.
It talks to your hardware. **Kernels** installs and removes kernels and chooses
which one starts.

![The Kernels page with its kernel cards](images/kernels.png)

> [!TIP]
> Keep a second kernel installed, such as `linux-lts`. If an update of one
> kernel causes a problem, you can start the other one from the boot menu.

## Install a kernel

1. Click **Install** on a kernel under **Available**.
2. [Apply your changes](applying.md).
3. Restart the computer.

The headers are installed with the kernel. After the restart, the card of the
kernel in use says **Running**. If the computer still starts another kernel,
[make the new one the default](#boot-a-kernel-by-default).

## Remove a kernel

1. Click **Remove** on an installed kernel.
2. [Apply your changes](applying.md).

The running kernel and the last installed kernel cannot be removed, because the
computer would no longer start. To replace the running kernel, install
another one, restart into it and remove the old one.

If **Remove** is greyed out on every kernel, restart the computer first. This
happens after an update of the running kernel.

## Boot a kernel by default

1. Click **Set as Default…** on the kernel. [Boot Options](boot-options.md)
   opens.
2. Click **Queue as Default**.
3. [Apply your changes](applying.md).

The default kernel says **Default**. If no kernel says so, the app cannot tell
which one it is, for example because the boot menu starts the kernel you used
last.

## Install missing headers

Some drivers, such as [NVIDIA](https://wiki.archlinux.org/title/NVIDIA) and
[VirtualBox](https://wiki.archlinux.org/title/VirtualBox), are built on your
computer for each kernel. This needs the headers of the kernel.

If a kernel says **Headers missing**, click **Queue Headers**, or **Queue All
Headers** for every kernel. Then [apply your changes](applying.md).

If the button is missing, the kernel is older than the one in the repository.
[Update the system](maintenance.md#update-and-clean-up) first.

## Build missing DKMS modules

[DKMS](https://wiki.archlinux.org/title/Dynamic_Kernel_Module_Support) builds
these drivers again for each new kernel. **DKMS modules** on the card of a
kernel shows whether this worked:

| State                  | Meaning                                                  |
| ---------------------- | -------------------------------------------------------- |
| `installed`            | The driver is ready.                                     |
| `built, not installed` | The driver is built, but the kernel does not use it yet. |
| `missing`              | The driver is not built for this kernel.                 |
| `broken`               | The source of the driver is gone.                        |

1. Click **Queue Module Builds** on the kernel, or **Queue All Builds** for
   every kernel.
2. [Apply your changes](applying.md).

If a kernel says **Headers missing**, DKMS cannot build anything for it.
[Install the headers](#install-missing-headers) first.

If a driver is `broken`, install its package again, for example `nvidia-dkms`,
and then build it.

## If the list stays empty

| Message                                                             | What to do                                               |
| ------------------------------------------------------------------- | -------------------------------------------------------- |
| **No kernels found**                                                | [Update the system](maintenance.md#update-and-clean-up). |
| **Kernels are not available on this system**                        | This page only works on Arch based systems.              |
| **DKMS is not installed, so there are no driver modules to build.** | Nothing. Your system does not need DKMS.                 |
| **dkms could not list its modules.**                                | Run `dkms status` in a terminal to see the reason.       |

## See also

- [Boot Options](boot-options.md)
- [Maintenance](maintenance.md)
- In the ArchWiki: [Kernel](https://wiki.archlinux.org/title/Kernel),
  [DKMS](https://wiki.archlinux.org/title/Dynamic_Kernel_Module_Support)
