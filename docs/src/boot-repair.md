# Boot Repair

**Boot Repair** helps if your installed system does not start any more. You use
it from the Garuda live ISO.

> [!WARNING]
> A repair replaces the boot loader on the disk you choose. This cannot be
> undone. Read the dialog before you confirm, and back up important files first
> if you can.

![The Boot Repair page with its target pickers](images/boot-repair.png)

## Before you start

1. Start the computer from the Garuda live ISO.
2. Open **Boot Repair** in the sidebar.
3. Check **Started through**. It must match your installed system, which is
   **UEFI** on most computers made after 2012. If it does not match, restart and
   choose the other entry of the USB stick in the boot menu of your computer.

If your system is encrypted, you need its passphrase.

## Choose the system

Choose the partition of the installed system under **Root partition**. The size
and the name help you to find it.

Leave **Location of the system** as it is for Garuda Linux. If you have plugged
in a disk later, click **Read Again**.

## Choose the repair

| What you see                                          | Repair                                                    |
| ----------------------------------------------------- | --------------------------------------------------------- |
| The computer finds no system, or shows `grub rescue>` | [Reinstall the boot loader](#reinstall-the-boot-loader)   |
| The boot menu is empty or lacks a kernel              | [Build the boot files again](#build-the-boot-files-again) |
| The start begins and then stops                       | [Build the boot files again](#build-the-boot-files-again) |

### Reinstall the boot loader

1. Choose the **EFI system partition**, or the **Disk for the boot loader** if
   the computer was started through BIOS. It is on the disk your computer starts
   from.
2. Click **Reinstall the Boot Loader…**.
3. Check the names of the partitions in the dialog. For an encrypted system,
   enter its passphrase.
4. Click **Reinstall the Boot Loader** and enter the password if you are asked
   for it.

![The question before the boot loader is installed again, with the partitions it writes to](images/boot-repair-question.png)

### Build the boot files again

1. Click **Build the Boot Files Again…**.
2. Check the dialog. For an encrypted system, enter its passphrase.
3. Click **Build the Boot Files Again** and enter the password if you are asked
   for it.

## After the repair

If the page says **The repair finished without an error**, restart the computer
and remove the live medium.

If the repair failed, **Show Console** shows which step went wrong. Your disks
are closed properly in this case as well. You can try again.

## If the system cannot be repaired here

| Message or problem                                                     | What to do                                                                |
| ---------------------------------------------------------------------- | ------------------------------------------------------------------------- |
| **The running system uses the disk of this partition**                 | Close the disk in the file manager and click **Read Again**.              |
| **No EFI system partition was found**                                  | Your system was probably installed for BIOS. Start the live ISO that way. |
| **No installed system was found**                                      | The disk is not connected, or it has no Linux partition.                  |
| The Console says that the partition has no `grub-install` or `bootctl` | You chose the wrong partition.                                            |

Systems with a separate `/boot` partition and GRUB cannot be repaired on this
page. Use **Repair an Installed System** on [Home](home.md#on-the-live-iso),
which opens a shell inside the installed system, and see
[GRUB](https://wiki.archlinux.org/title/GRUB) in the ArchWiki.

## See also

- [Boot Options](boot-options.md)
- [Home and system status](home.md)
- In the ArchWiki: [Arch boot
  process](https://wiki.archlinux.org/title/Arch_boot_process), [EFI system
  partition](https://wiki.archlinux.org/title/EFI_system_partition),
  [chroot](https://wiki.archlinux.org/title/Chroot)
