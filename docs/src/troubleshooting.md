# Troubleshooting

This page lists the most common problems and how to solve them. If your problem
is not here, collect a report on [Diagnostics](diagnostics.md) and ask in the
[Garuda Linux forum](https://forum.garudalinux.org/).

| What happens                    | See                                                                                                                                                                                                                                 |
| ------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| **Apply** does not work         | [No password dialog](#no-password-dialog-could-be-shown), [password not accepted](#the-password-dialog-was-closed-or-the-password-was-not-accepted), [a step failed](#a-step-failed), [build order](#apply-waits-for-a-build-order) |
| Changes are missing             | [Not shown](#the-queued-changes-are-not-shown), [not saved](#queued-changes-are-not-saved)                                                                                                                                          |
| A page shows a message          | [Could not be read](#something-could-not-be-read), [not available](#something-is-not-available-on-this-system), [not known](#not-known-on-home)                                                                                     |
| The app does not open or closes | [App closed](#a-button-does-nothing-or-the-app-closed), [no graphics driver](#the-window-cannot-open-no-graphics-driver-can-draw-it), [not installed completely](#garuda-toolbox-is-not-installed-completely)                       |

## No password dialog could be shown

**Symptoms**

- The Console says "No password dialog could be shown. Log in to a desktop
  session with a polkit agent."

**Cause**

The program that asks for your password is not running. KDE Plasma and GNOME
start it by themselves, some window managers do not.

**Solution**

1. Install an [authentication
   agent](https://wiki.archlinux.org/title/Polkit#Authentication_agents), for
   example `polkit-kde-agent`.
2. Add it to the programs your window manager starts, then log out and in again.
3. Click **Apply** again. Your changes are still in the queue.

## The password dialog was closed or the password was not accepted

**Symptoms**

- The Console says that nothing was changed.

**Cause**

The dialog was canceled, the password was wrong, or your account is not an
administrator.

**Solution**

1. Click **Apply** again and enter your password.
2. If it is refused again, check that Caps Lock is off and that the keyboard
   layout is correct.
3. If your account is not an administrator, ask one to enter their password or
   to [make you an administrator](users.md#make-a-user-an-administrator).

## A step failed

**Symptoms**

- The Console says **Not all changes were applied** or **The changes could not
  be applied**, and one step says **Failed**.

**Cause**

A program reported an error. The reason is in the last lines of the output.

**Solution**

| Message                              | What to do                                                                                                                                                  |
| ------------------------------------ | ----------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `unable to lock database`            | Wait until every other update has finished. If none runs, use **Remove the pacman lock** on [Maintenance](maintenance.md#update-and-clean-up).              |
| `failed retrieving file`             | Check your internet connection, then [update the system](maintenance.md#update-and-clean-up).                                                               |
| A message about a signature or a key | Use **Refresh keyring** on [Maintenance](maintenance.md#update-and-clean-up).                                                                               |
| `exists in filesystem`               | See [Failed to commit transaction](<https://wiki.archlinux.org/title/Pacman#%22Failed_to_commit_transaction_(conflicting_files)%22_error>) in the ArchWiki. |
| Not enough free disk space           | Use **Clean package cache** on [Maintenance](maintenance.md#update-and-clean-up) or delete large files.                                                     |

Then click **Apply** again. Changes that have worked are not repeated.

If you do not understand the message, [share the
output](console.md#copy-or-share-the-output) and ask in the forum.

## Garuda Toolbox was updated while it was open

**Symptoms**

- The [Console](console.md) says **Garuda Toolbox was updated while it was
  open** and applies nothing.

**Cause**

An update replaced the part that makes the changes, and the open window is still
the older version.

**Solution**

1. Click **Restart Garuda Toolbox** in the Console. Your queued changes are
   kept.
2. Click **Apply** again.

## Something could not be read

**Symptoms**

- A message on a page or at the bottom of the window says that something could
  not be read.

**Cause**

A file or a program that the app needs did not answer.

**Solution**

1. Point at the **i** button beside the message to see the reason.
2. Fix the cause, if the reason names one.
3. Click **Read Again**, or press `F5`.
4. If the message stays, restart the computer.

## Something is not available on this system

**Symptoms**

- A page says **not available on this system**.

**Cause**

Your system does not have what the page works with. For example, some tools only
exist on Garuda Linux. This is not an error.

**Solution**

You do not have to do anything, unless you need the page.

## Not known on Home

**Symptoms**

- A tile on [Home](home.md) says **Not known**.

**Cause**

A check could not run, most often because there was no internet connection.

**Solution**

1. Check your connection on [Network](network.md).
2. Click **Read Again** beside **System Status**.
3. If it still fails, click **Show Details** to see the reason.

## A button does nothing or the app closed

**Symptoms**

- A click has no effect, or the window closes by itself.

**Cause**

This is an error in Garuda Toolbox.

**Solution**

1. Close the app and open it again. Your queued changes are kept.
2. Report the problem on the [issue
   tracker](https://gitlab.com/garuda-linux/applications/toolbox/-/issues) and
   describe what you clicked.
3. Attach the file `~/.local/state/garuda-toolbox/crash.log`, if it exists. Read
   it first, since it can contain names of your folders.

## The window cannot open: no graphics driver can draw it

**Symptoms**

- The app does not open. In a terminal, it says
  `no graphics driver can draw it`.

**Cause**

There is no working [Vulkan](https://wiki.archlinux.org/title/Vulkan) or OpenGL
driver.

**Solution**

1. Install the Vulkan driver of your graphics card, see
   [Vulkan](https://wiki.archlinux.org/title/Vulkan#Installation) in the
   ArchWiki.
2. If this does not help, install `vulkan-swrast`, which works without a
   graphics card but is slower.

## Garuda Toolbox is not installed completely

**Symptoms**

- The window only shows **Garuda Toolbox Is Not Installed Completely**.

**Cause**

Files of the app are missing.

**Solution**

1. Run `sudo pacman -S garuda-toolbox` in a terminal.
2. Open the app again.

## Apply waits for a build order

**Symptoms**

- **Apply** is greyed out while a package from the AUR is in the queue.

**Cause**

Before an AUR package is built, the app asks `paru` which other packages it
needs. **Apply** waits for the answer.

**Solution**

1. Wait a moment.
2. If **Apply** stays greyed out, click **Review** to see the reason beside the
   package.
3. If `paru` is missing, install it on [Packages](packages.md).
4. To apply your other changes, remove the package from the list.

## The queued changes are not shown

**Symptoms**

- [Home](home.md) says that `garuda-toolbox queue apply` runs in a terminal.

**Cause**

The changes are being applied in a terminal. The window waits, so that nothing
runs twice.

**Solution**

1. Wait until the command has finished, or press `Ctrl+c` in the terminal to
   stop it.
2. The window then shows the changes that are left.

## Queued changes are not saved

**Symptoms**

- A dialog **Queued changes are not saved** opens with the window.

**Cause**

The app does not know your home folder. This happens if it was not started from
your desktop, for example by a service.

**Solution**

1. Close the window. The changes in the queue are lost.
2. Open the app from the application menu.

## See also

- [The Console](console.md)
- [Diagnostics](diagnostics.md)
- In the ArchWiki: [General
  troubleshooting](https://wiki.archlinux.org/title/General_troubleshooting),
  [pacman](https://wiki.archlinux.org/title/Pacman#Troubleshooting)
