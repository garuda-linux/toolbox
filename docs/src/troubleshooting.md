# Troubleshooting

These are the messages Garuda Toolbox shows when something does not work,
with why they appear and what to do. Each page's own guide lists the
messages that only that page shows.

## No password dialog could be shown

**Symptoms**

- After **Apply**, the Console says: "No password dialog could be shown.
  Log in to a desktop session with a polkit agent."

**Cause**

Changes that need administrator rights ask for a password through polkit.
Plasma, GNOME and most desktops start the program that shows this dialog.
Some window managers and remote sessions do not.

**Solution**

1. Install an authentication agent, for example `polkit-kde-agent` or
   `polkit-gnome`.
2. Start it with your session, for example from your window manager's
   autostart file.
3. Apply the changes again. They stay queued until then.

On the [command line](cli.md) the app asks through `sudo` instead when no
password dialog can be shown.

## The password dialog was closed or the password was not accepted

**Symptoms**

- After **Apply**, the Console says: "The password dialog was closed or the
  password was not accepted. Nothing was changed."

**Cause**

One of:

- **Cancel** was pressed in the password dialog of KDE Plasma, which
  reports a cancel the same way as a wrong password.
- The password was wrong or does not belong to an administrator.
- Your account is in neither the `wheel` nor the `sudo` group.

**Solution**

1. Apply the changes again and enter the password.
2. If it is still refused, ask an administrator to enter their password in
   the dialog, or to add your account to `wheel` on the
   [Users and Groups](users.md) page.

## The password dialog was closed

**Symptoms**

- The Console says: "The password dialog was closed. Nothing was changed."

**Cause**

The dialog was cancelled or closed.

**Solution**

1. Click **Apply** in the footer again and enter the password.

## A step failed

**Symptoms**

- The Console says **Not all changes were applied**, and the
  failed step says **Failed** with its exit code.
- A desktop notification says: "A step failed. The Console shows what
  happened."

**Cause**

A program of that step reported an error. Its own message is in the
Console's terminal. A common one from pacman is `unable to lock database`:
another package manager is running, or an earlier run was stopped while it
held the lock.

**Solution**

1. Read the program's message in the [Console](console.md).
2. For `unable to lock database`, wait until any other package manager or
   update has finished. When none runs and the message stays, use **Remove
   the pacman lock** on [Maintenance](maintenance.md). It refuses while
   pacman runs. The Console offers **Open Maintenance** when a run that
   failed or was stopped left the lock.
3. Apply the remaining changes again. Steps that already ran stay applied.

## Something could not be read

**Symptoms**

- A message at the top of a page says a part could not be read, for
  example "The GRUB settings could not be read".
- The status bar at the bottom of the window says **Some parts of the
  system could not be read** and names them.
- The status bar says **The system could not be read**, and Kernels,
  Languages, Users and Groups and the **Drivers** tab of Network say the
  same with **Read Again** in place of their lists. Components, Gaming,
  System Tweaks and the Setup Assistant say it with **Read Again** above
  their lists, which stay. **Apply** waits, and
  the list of changes says why with **Read Again**. The first read of the
  system stopped before it ended.

**Cause**

A program or file the page reads failed. The page shows that part as not
known. In a session without a user session bus, for example over plain
SSH, user services cannot be read at all.

**Solution**

1. Point at or focus the **i** button after the message in the status bar.
   It lists each part with the error the system gave, for example
   `/etc/kernel/install.conf: Permission denied`.
2. Fix the cause, then click **Read Again** in the message, or press `F5`.
3. The round arrow in the status bar reads the whole system again.

When the boot loader itself cannot be read, the Boot Options page shows
neither GRUB nor systemd-boot settings until the read works.

## Something is not available on this system

**Symptoms**

- A page or a section says **not available on this system**, for example
  "Kernels are not available on this system".

**Cause**

The system lacks what the page works with: pacman's package databases,
GRUB, NetworkManager or a Garuda tool on a system that is not Garuda Linux.
This is not an error.

**Solution**

1. If you do not need that page, there is nothing to do. Each page's guide
   names what it needs.

## Not known on Home

**Symptoms**

- On [Home](home.md), a figure says **Not known**, and a message says how many
  checks could not run, for example "One check could not run, so its result is
  missing." **Show Details** names each check, for example the repository
  updates, and the reason.

**Cause**

One of the status checks failed, for example `checkupdates` without an
internet connection.

**Solution**

1. Click **Read Again** beside **System Status** once the network works.
2. When it keeps failing, open [Diagnostics](diagnostics.md) and collect
   the system information for a forum post.

## A button does nothing or the app closed

**Symptoms**

- A click has no effect and a page shows old data, or the window closed on
  its own.

**Cause**

A bug in Garuda Toolbox. The app writes every such error with the place in
the code to `~/.local/state/garuda-toolbox/crash.log`. Once the file reaches
1 MiB, it is renamed to `crash.log.1` and a new one starts.

**Solution**

1. Close and reopen the page or the app.
2. Report the problem in the Garuda Linux forum and attach `crash.log`, and
   `crash.log.1` if it exists.
   Only you can read the file, as it may contain paths of your home folder.

## The window cannot open: no graphics driver can draw it

**Symptoms**

- The window does not open. In a terminal, `garuda-toolbox` prints `error: the
window cannot open: no graphics driver can draw it`.

**Cause**

The app draws its window with Vulkan or OpenGL, and found a driver for neither.

**Solution**

1. Install the Vulkan driver of your graphics card, or `vulkan-swrast`, which
   draws without one.
2. When the variable `WGPU_BACKEND` is set, unset it, as it limits which
   drivers the app tries.

## Garuda Toolbox is not installed completely

**Symptoms**

- The window shows only **Garuda Toolbox Is Not Installed Completely** and
  **Quit**.
- `garuda-toolbox doctor` reports
  `/usr/share/garuda-toolbox/catalog is missing`.

**Cause**

The folder with the catalogs of apps, components and settings is missing.
Without it every page would be empty.

**Solution**

1. Reinstall the package: `sudo pacman -S garuda-toolbox`.
2. Start the app again.

Commands that need no catalog, such as `garuda-toolbox status`, keep
working meanwhile.

## Apply waits for a build order

**Symptoms**

- **Apply** is greyed out and its tooltip says it waits for the build orders
  of the queued AUR packages.
- The Console does not open, and the queue keeps the AUR package.

**Cause**

Each queued AUR package needs its build order, the list of the packages paru
builds and installs with it. Garuda Toolbox reads it from paru when you queue
the package, and again before every apply. While the read runs, **Apply** waits
for it. The order cannot be read when paru is missing or the build folder of
your account cannot be used. A package the AUR does not have is taken out of
the queue with a message.

**Solution**

1. Wait until **Apply** is no longer greyed out. The read takes a moment.
2. If it stays greyed out, remove the AUR package from the list with its
   remove button, then apply the rest.
3. To try the package again, queue it again from the **Packages** page.
4. If paru is not installed, install it with the package manager first.

**Prevention**

Queue an AUR package only when its page in the AUR lists it. Apply the queue
once the read has finished.

## The queued changes are not shown

**Symptoms**

- Home says that garuda-toolbox queue apply runs in a terminal, so the queued
  changes are not shown yet.
- A click on **Apply** says that Apply waits until garuda-toolbox queue apply
  in the terminal is done.

**Cause**

`garuda-toolbox queue apply` holds the queue for as long as it runs. A
window that opens meanwhile does not load the queue, so no change runs
twice.

**Solution**

1. Let `garuda-toolbox queue apply` finish in its terminal, or stop it with
   `Ctrl+c`.
2. Wait a second. The window loads what is left in the queue by itself and
   the message on Home goes away. Changes you queued in the window meanwhile
   stay queued.
3. Click **Apply** to run what is left.

## Queued changes are not saved

**Symptoms**

- A dialog **Queued changes are not saved** opens with the window.
- `garuda-toolbox queue` commands print `error: the queue has no folder:
set HOME or XDG_STATE_HOME to an absolute folder`.

**Cause**

Garuda Toolbox keeps the queue in `$XDG_STATE_HOME/garuda-toolbox`, or in
`~/.local/state/garuda-toolbox` without it. When the environment names
neither an absolute `HOME` nor an absolute `XDG_STATE_HOME`, there is no
folder for it, which happens when the app is started from a service or with
`env -i`.

**Solution**

1. Close the window. The changes queued in it are lost.
2. Start Garuda Toolbox from your desktop session, or set `HOME` to your home
   folder, for example `HOME=/home/ada garuda-toolbox`.

> **Note:** Without a folder for the queue the window still works. Changes
> you queue stay until the window closes, and **Apply** runs them.

## See also

- [Review and apply changes](applying.md)
- [The Console](console.md)
- [Diagnostics](diagnostics.md)
