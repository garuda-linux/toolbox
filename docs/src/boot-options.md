# Boot Options

**Boot Options** changes how your computer starts: which entry of the boot menu
is used, how long the menu waits, the kernel parameters and the look.

![The Boot Options page with the boot menu settings](images/boot.png)

The page works with [GRUB](https://wiki.archlinux.org/title/GRUB) and
[systemd-boot](https://wiki.archlinux.org/title/Systemd-boot) and shows the
settings of the one your computer uses.

> [!WARNING]
> A wrong setting can keep the computer from starting. Read [Undo a
> change](#undo-a-change) before you change kernel parameters.

All changes on this page wait until you [apply them](applying.md).

## Choose what starts by default

Choose an entry under **Default entry**. Reading the boot menu may ask for your
password.

If you want the computer to start what you used last, turn on **Remember the
last entry** instead.

To start another kernel by default, you can also use **Set as Default…** on
[Kernels](kernels.md#boot-a-kernel-by-default). A note on this page then asks
you to confirm with **Queue as Default**.

## Change how long the menu waits

Set the seconds under **Menu timeout**. With **The menu waits for a key**, the
menu stays until you choose an entry.

> [!TIP]
> Keep at least a few seconds. Otherwise it is difficult to reach the menu if a
> kernel does not start.

## Show other systems in the menu

On GRUB, turn on **Search for other operating systems** to add Windows or
another Linux to the menu. The package `os-prober` has to be installed. See
[Dual boot with
Windows](https://wiki.archlinux.org/title/Dual_boot_with_Windows) in the
ArchWiki.

**Group entries in submenus** hides older kernels in a submenu.

On systemd-boot, three settings take their place. **Default** leaves the choice
to systemd-boot:

| Setting                               | Effect                                                          |
| ------------------------------------- | --------------------------------------------------------------- |
| **Entries systemd-boot finds itself** | Shows other systems on the same EFI partition, such as Windows  |
| **Firmware settings entry**           | Shows an entry that opens the UEFI settings of your computer    |
| **Edit entries at boot**              | Allows changing the kernel parameters in the boot menu with `e` |

## Change kernel parameters

[Kernel parameters](https://wiki.archlinux.org/title/Kernel_parameters) change
how the kernel handles your hardware. Common ones have their own switch:

| Switch                                                  | Effect                                                                                                               |
| ------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------- |
| **Hide most boot messages (quiet)**                     | Turn it off to see what happens during the start.                                                                    |
| **Show a boot splash (splash)**                         | Shows an animation instead of text.                                                                                  |
| **Turn off CPU mitigations (mitigations=off)**          | Can make some processors faster, but removes the protection against attacks such as Spectre.                         |
| **Enable the Magic SysRq key (sysrq_always_enabled=1)** | Allows [emergency keys](<https://wiki.archlinux.org/title/Keyboard_shortcuts#Kernel_(SysRq)>) when the system hangs. |

![The kernel parameters with their field and switches, and the look of the menu below them](images/boot-parameters.png)

To add another parameter, type it into **New parameter**, for example
`nowatchdog`, and click **Add**. To remove one, click the cross beside it.

Some parameters weaken the security of the system. The page asks before it adds
one of them. In a terminal, they need `--force`:

```console
$ garuda-toolbox boot param add systemd.unit=rescue.target --force
```

If the page says that it cannot change the line, edit the file on [Config
Files](config-files.md) instead.

## Change the look

- **Show a boot splash (splash)** turns on
  [Plymouth](https://wiki.archlinux.org/title/Plymouth), which shows an
  animation while the computer starts. After you have applied it, choose a
  design under **Boot splash theme**.
- **GRUB background picture** and **GRUB theme** change the look of the GRUB
  menu. Click **Choose…** and select a file. Use a file outside your home
  folder, for example below `/usr/share`, since GRUB may not be able to read
  your home folder.

> [!NOTE]
> A new boot splash theme takes a while to apply, because the start files of
> every kernel are built again.

## Undo a change

If the computer still starts, set the old value on this page and apply again.

If the computer no longer starts:

1. Restart the computer and open the boot menu. If it does not show, hold
   `Shift` or press `Esc` while the computer starts. On systemd-boot, hold
   `Space`.
2. Select the entry and press `e` to edit it.
3. Remove the wrong parameter and start the entry, with `F10` on GRUB or `Enter`
   on systemd-boot. This only applies once.
4. Correct the setting on this page and apply it.

If you cannot edit the entry, start the Garuda live ISO and use [Repair an
Installed System](home.md#on-the-live-iso).

The file with your old settings is kept as well, with the ending `.bak`, for
example `/etc/default/grub.bak`.

## If the page offers nothing

If it says **GRUB is not the boot loader of this system**, your computer uses
another boot loader, such as rEFInd or Limine, which this page cannot change.

On the live ISO, the page changes the live system and not the installed one.

## See also

- [Kernels](kernels.md)
- [Boot Repair](boot-repair.md)
- In the ArchWiki: [Arch boot
  process](https://wiki.archlinux.org/title/Arch_boot_process),
  [GRUB](https://wiki.archlinux.org/title/GRUB),
  [systemd-boot](https://wiki.archlinux.org/title/Systemd-boot), [Kernel
  parameters](https://wiki.archlinux.org/title/Kernel_parameters)
