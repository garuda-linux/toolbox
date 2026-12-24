# Boot Options

**Boot Options** changes how GRUB starts your system: the entry it boots, how
long the menu waits, the parameters the kernel gets, the boot splash and the
look of the menu. On a system that starts with systemd-boot it shows the
settings of systemd-boot instead, see [On systemd-boot](#on-systemd-boot).

A changed setting shows **Changes with Apply** beside its name. Changes
wait in the queue until you apply them, see
[Review and apply changes](applying.md).

![The Boot Options page with the boot menu settings](images/boot.png)

## Before you start

The page works on systems that boot with GRUB or systemd-boot. For GRUB it
reads the settings from `/etc/default/grub`, and again when another program
changes that file. On a system with neither (rEFInd,
Limine) it shows **GRUB is not the boot loader of this system** and offers
nothing to change. When GRUB and its menu are installed and the file is gone,
or the file holds something that is no list of GRUB settings, the page says
**The GRUB settings could not be read** in place of showing default values.

> **Warning:** These settings decide whether and how your system starts. A
> wrong kernel parameter can keep it from booting. Know how to reach the GRUB
> menu (hold `Shift` or press `Esc` while the computer starts) and how to edit
> an entry there with `e` before you change parameters.

## What happens when you apply

1. The app changes only the values of the settings you queued in
   `/etc/default/grub`. Comments, the order of the lines and every other
   setting stay as they are. A setting that is commented out in the file is
   switched on in its place. A missing one is added at the end.
   The file is read again for this, so an edit another program made
   meanwhile stays. If it changed a value you queued as well, your value
   wins. The Console names every value that is replaced.
2. The file as it was before is kept as `/etc/default/grub.bak`.
3. `grub-mkconfig -o /boot/grub/grub.cfg` runs once and builds the boot menu
   from the file, however many settings you changed. It runs with the
   `LANG` of `/etc/locale.conf`, so the menu keeps the system language.
4. A new boot splash theme is set last, because it builds the initramfs (the
   small start-up system the kernel loads first) again.

To undo a change before you apply, set the old value again or remove the
change from the list behind **Review** in the footer. To undo it
afterwards, set the old value and apply once more, or copy
`/etc/default/grub.bak` back with the **Config Files** page and run
`grub-mkconfig -o /boot/grub/grub.cfg` as root.

## Choose the entry that boots by default

**Default entry** under **Boot Menu** lists the entries of the boot menu.
Entries inside a submenu name it, for example
`Garuda Linux, with Linux linux-lts (in Advanced options for Garuda Linux)`.

1. Pick the entry.
2. Apply the queue.

The app writes the entry's id to `GRUB_DEFAULT`, so the choice still fits when
an update changes the order of the menu.

Usually only an administrator can read the boot menu (`/boot/grub/grub.cfg`).
The app reads only the titles and ids of the entries, after you enter your
password. When that is refused, the list stays empty and the text
below it says so. **Read Again** at the top right, or `F5`, asks once more.

The list holds the entries GRUB shows on this computer. Some entries are only
in the menu of a UEFI machine (**UEFI Firmware Settings**) or only in that of a
BIOS machine, and the app offers only those of the firmware the system started
with. An entry the file names by its number counts the same way.

An entry the file names but the menu does not have shows as written, with
`(not in the boot menu)` behind it.

### Coming from the Kernels page

**Set as Default…** on an installed kernel of the [Kernels](kernels.md) page
opens this page with a note above the settings that names the kernel and
offers its entry. Nothing is queued yet:

- **Queue as Default** queues the kernel's entry. Then apply the queue.
- **Do Not Change** closes the note and leaves the default as it is.
- Picking another entry in **Default entry** yourself queues that one, as
  always.

The note says so when the kernel already is the default, when the boot menu
has no entry for it, and when **Remember the last entry** is on (switch that
off first).

## Remember the last entry

Switch on **Remember the last entry** to make GRUB boot what you booted last.
The app sets `GRUB_SAVEDEFAULT=true` and `GRUB_DEFAULT=saved`. **Default
entry** then shows **The entry booted last** and cannot be changed. The
switch is on only with `GRUB_SAVEDEFAULT=true`: `GRUB_DEFAULT=saved` alone
boots the entry `grub-set-default` stored but saves no new one. **Default
entry** then shows **The saved entry**, and picking an entry there names
it instead.

Switching it off sets `GRUB_SAVEDEFAULT=false` and names an entry again: the
one the file named before, or the first one of the list.

## Change how long the menu waits

Set **Menu timeout** to the seconds the menu waits before it boots the default
entry, from 0 to 300. With 0 the menu does not wait at all. Pick **The menu
waits for a key** in its list to keep the menu open until a key is pressed.

## Show or hide submenus and other systems

| Switch                                 | On                                                    | Off                             |
| -------------------------------------- | ----------------------------------------------------- | ------------------------------- |
| **Group entries in submenus**          | Older kernels and fallback entries sit in a submenu   | Every entry is in the top menu  |
| **Search for other operating systems** | `os-prober` adds other installed systems (Windows, …) | Only this system is in the menu |

**Search for other operating systems** needs the `os-prober` package. Without
it `grub-mkconfig` finds no other system.

## Change kernel parameters

**Parameters passed to the kernel** under **Kernel Parameters** lists the
words of `GRUB_CMDLINE_LINUX_DEFAULT`, one chip per parameter. The four
parameters with their own switch below show on the switches instead.

- To add one, type it into **New parameter** (for example `nowatchdog` or
  `loglevel=3`) and click **Add** or press `Enter`.
- To remove one, click the button with the cross on its chip. Its tooltip
  names the parameter.

A queued change holds only the words you add and remove. When you apply, they
go into the line as it is then, so a parameter that something else added in the
meantime stays.

A line that holds quotes or a shell variable (for example
`acpi_osi="Windows 2015"` or `$EXTRA`) is shown as it is and cannot be changed
here. Edit `/etc/default/grub` on the **Config Files** page instead. When the
line gets such characters while a change is queued, the change is not applied.

A parameter is one word of letters, digits and `_ - . , : = / @ + % ! ~ ^ [ ]`.
Blanks, quotes, backslashes and dollar signs are refused, and the page says
why under the field. This keeps a typing mistake from breaking the file,
which the system reads as a script. A parameter cannot start with `-` or
`=` and has at most 255 characters, and the whole line holds at most 1024.

Some parameters open a root shell at boot or switch a security layer off:
`init=`, `rd.break`, `systemd.unit=`, `systemd.debug-shell`, `lockdown=`,
`module.sig_enforce`, `selinux=0` and `apparmor=0`. Before one of them is
queued, the page asks **Add … ?**. On the command line it needs `--force`:

```console
$ garuda-toolbox boot param add systemd.unit=rescue.target --force
```

Four common parameters have their own switch:

| Switch                                                  | Parameter                | What it does                                                       |
| ------------------------------------------------------- | ------------------------ | ------------------------------------------------------------------ |
| **Hide most boot messages (quiet)**                     | `quiet`                  | Off shows every kernel message while the system starts             |
| **Show a boot splash (splash)**                         | `splash`                 | Shows Plymouth's animation instead of text                         |
| **Turn off CPU mitigations (mitigations=off)**          | `mitigations=off`        | More speed on some processors, less protection against CPU attacks |
| **Enable the Magic SysRq key (sysrq_always_enabled=1)** | `sysrq_always_enabled=1` | Keeps the emergency key combinations switched on                   |

> **Warning:** **Turn off CPU mitigations (mitigations=off)** removes the
> protection against attacks such as Spectre and Meltdown. Switch it on only
> when you know why you want it.

## Use a boot splash

Switch on **Show a boot splash (splash)**. When the `plymouth` package is not
installed, its installation is queued with the parameter. Switching the splash
off again before you apply takes that back.

With the splash on, **Boot splash theme** under **Appearance** lists the
installed Plymouth themes:

1. Pick a theme.
2. Apply the queue.

The app runs `plymouth-set-default-theme` with the theme, then builds the
initramfs again with `dracut-rebuild`, or with `mkinitcpio -P` on a system
without it. That takes a while.

Right after Plymouth was queued the list is empty. Apply first, then choose a
theme.

In a virtual machine the page shows a warning while the splash is on, because
the splash works only in a limited way there.

## Change the look of the GRUB menu

Under **Appearance**:

- **GRUB background picture** is a PNG, JPEG or TGA picture behind the menu
  (`GRUB_BACKGROUND`).
- **GRUB theme** is the `theme.txt` file of a GRUB theme (`GRUB_THEME`), usually
  below `/usr/share/grub/themes`. A theme brings its own background.

For each of them:

1. Click **Choose…** and pick the file in your desktop's file dialog.
2. Apply the queue.

The file dialog comes from the desktop portal (`xdg-desktop-portal`). On a
desktop without one, **Choose…** opens nothing.

The **×** button beside **Choose…** (screen readers call it **Clear** and the
row's name) comments the setting out in the file, so GRUB uses none. It is
greyed out while nothing is set.

A fresh Garuda system sets no picture, so the page shows none. The older
garuda-boot-options wrote the picture to another variable,
`GRUB_MENU_PICTURE`, which some GRUB themes read. When the file has that
line, the page shows its picture with the note **Set in /etc/default/grub as
GRUB_MENU_PICTURE, which some GRUB themes read. Choose a picture to replace
it.** A picture you choose is written to `GRUB_BACKGROUND` and the
`GRUB_MENU_PICTURE` line stays as it is. The **×** button is greyed out for
that picture. After you cleared a picture of your own, the
`GRUB_MENU_PICTURE` picture shows again.

GRUB reads the file while the computer starts, before your home folder may be
unlocked. Pick a file on a partition GRUB can read, for example below
`/usr/share` or `/boot`.

## On systemd-boot

New Garuda installs start with systemd-boot and one unified kernel image (UKI)
per kernel, built with the kernel command line inside. The page tells the two
boot loaders apart by what started the system, so a GRUB left on the disk does
not count.

The **Boot Menu** card changes `loader/loader.conf` on the EFI system
partition:

- **Default entry**: the entry that starts when you do not pick another. A
  kernel is saved by its kind, not its version (`garuda-*-garuda.efi`), so it
  stays the default after kernel updates. Snapshot entries of snapper are not
  offered, because they disappear when snapper deletes the snapshot.
- **Set as Default…** on the [Kernels](kernels.md) page opens the same note as
  on GRUB, see [Coming from the Kernels page](#coming-from-the-kernels-page). It
  offers the kernel's image, saved by its kind like the default entry. A kernel
  without an image yet shows **systemd-boot has no image of the kernel … yet**.
  The fallback image is never offered.
- **Remember the last entry**: starts the entry you picked last time
  (`default @saved`). Switching it off goes back to the first entry.
- **Menu timeout**: systemd-boot's default, a number of seconds, **The menu
  waits for a key**, or **Hidden unless a key is held at start**.
- **Edit entries at boot**, **Entries systemd-boot finds itself** and **Firmware
  settings entry**: three segments, **Default**, **On** and **Off**. **Default**
  removes the line so systemd-boot decides.

Applying changes only the queued lines. Every other line stays, including the
ones garuda-common-settings adds, and the old file stays beside it as
`loader.conf.bak`. systemd-boot reads the file at each start, so nothing is
built afterwards.

The EFI system partition is readable by root only, so reading the menu may
ask for an administrator's password.

A warning over the card names entry files that could not be read and
entries past the first 256, which the page leaves out. The page changes
none of these files.

### Change kernel parameters on systemd-boot

**Kernel Parameters** works as described in
[Change kernel parameters](#change-kernel-parameters), with the chips, **New
parameter** and the four switches. It writes `/etc/kernel/cmdline` instead of
`/etc/default/grub`.

- `root=`, `rootflags=` and `rw` have no remove button. Without them the
  system finds no root file system to start.
- Without `/etc/kernel/cmdline`, kernel-install builds the images with the
  command line the system started with. The card then shows those
  parameters from `/proc/cmdline` and says **The first change creates the
  file**.
- A system that builds its boot entries without kernel-install, such as
  NixOS, shows only **This system has no /etc/kernel/cmdline. Its boot
  entries carry their own parameters.**
- A command line with quotes or other characters the page does not change
  is shown as it is. Edit `/etc/kernel/cmdline` on the **Config Files**
  page instead.

With **Show a boot splash (splash)** on, **Appearance** shows **Boot splash
theme**. The GRUB picture and theme do not exist on systemd-boot.

When you apply:

1. The app writes the parameters to `/etc/kernel/cmdline`. The file as it
   was before is kept as `/etc/kernel/cmdline.bak`.
2. A new theme is set with `plymouth-set-default-theme`.
3. The kernel images are built once at the end, however many changes you
   queued. With a new theme, `dracut-rebuild` (or `mkinitcpio -P`) builds
   the initramfs first. Then Garuda's `/usr/lib/garuda/kernel-install-uki add`
   builds the images, or `kernel-install add-all` on a system without it.
   That takes a while.

> **Warning:** A wrong kernel parameter can keep the system from starting.
> To undo a change afterwards, set the old value and apply once more, or
> copy `/etc/kernel/cmdline.bak` back with the **Config Files** page and run
> `/usr/lib/garuda/kernel-install-uki add` as root.

On the command line, `boot show`, `boot entries`, `boot set` and
`boot param` work on systemd-boot too.

## On other systems

- Other Arch based systems: the page works wherever GRUB or systemd-boot is
  the boot loader. Garuda's own GRUB theme and its settings are ordinary
  lines of the file.
- Live ISO: the page works on the files of the live system itself. It does
  not change an installed system from the live ISO.

## See also

- [Review and apply changes](applying.md)
- [Config Files](config-files.md)
- [Kernels](kernels.md)
- [The Console](console.md)
- [The command line](cli.md)
