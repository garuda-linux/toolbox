# Maintenance

The **Maintenance** page updates and cleans up packages, refreshes mirrors
and resets application settings. Open it with **Maintenance** in the
sidebar. It has three tabs at the top right: **Common**, **Reset Settings**
and **Repairs**. The round arrow beside them, **Read Again** (or `F5`),
checks which tools are installed and reads the system again, for example
after you have installed a tool elsewhere. When that check fails, a note
with its own **Read Again** stands in place of the tools and the repairs.

![The Maintenance page with the Package care rows and their Run now buttons](images/maintenance-common.png)

## Update and clean up

The rows under **Package Care** on **Common** change the system:

| Row                        | What it does                                                                                                                                                   |
| -------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| **Update system**          | Updates every package, with `garuda-update` when it is installed, else with `pacman -Syu`                                                                      |
| **Remove orphans**         | Removes packages that were installed as dependencies and are no longer needed                                                                                  |
| **Clean package cache**    | Deletes old versions of installed packages, packages that are no longer installed and interrupted downloads from the cache (`paccache -ruk0`, `paccache -rk1`) |
| **Refresh keyring**        | Downloads the newest signing keys of the package repositories                                                                                                  |
| **Remove the pacman lock** | Deletes a lock left behind by an interrupted update                                                                                                            |

Each row has a button and a menu:

- **Run Now** runs it at once and shows the **Console**. It is grayed out
  while no package is an orphan or pacman's database is not locked, and the
  row says so.
- The **⋮** menu holds **Queue** and the action, for example **Queue
  Update** or **Queue Removal**. It puts the row into the queue, so it runs
  with your other changes. The row then says **Runs with Apply**, and the menu
  **Remove from Queue**. Click it to take the row out of the queue again.

A button that runs at once shows a small window with a play mark, here and on the
other pages.

Queued rows run in a fixed order, whatever order you queued them in: the
keyring and the lock first, then the update. The clean-up runs after all
other queued system changes, so it also catches what a queued package
removal leaves behind.

> **Note:** **Remove the pacman lock** does nothing while pacman runs. The
> lock protects a running update, and removing it then could damage the
> package database.

**Remove orphans** and **Clean package cache** ask first, with a red
button, because they delete packages. Orphan removal also lets pacman list
the packages and ask in the Console before it removes them. It repeats
until no orphan is left, as removing one can leave others. A package the
system needs stays installed and is named in the Console. The clean-up
of the cache keeps the newest cached version of each installed package.
While another program downloads packages, interrupted downloads stay. The
Arch Linux Archive has older versions of Arch Linux packages only, so those
of Chaotic-AUR and AUR packages can then only come back from a snapshot.

All five need your password. While changes are applied, the buttons wait
for the end and a note at the top says so.

## Open a tool

The rows under **Tools** on **Common** open tools in their own window. When a
tool is missing, its button says **Install and Open…** and the row says that the
installation starts at once. Click it. The installation runs in the
**Console** and asks for your password, and the tool opens once the
installation has succeeded.
For **Refresh Chaotic-AUR mirrors** the ranking starts instead.

| Row                             | Tool                                                       |
| ------------------------------- | ---------------------------------------------------------- |
| **Refresh Arch mirrors**        | reflector-simple, to choose the fastest Arch Linux mirrors |
| **Refresh Chaotic-AUR mirrors** | rate-mirrors, see below                                    |
| **Btrfs Assistant**             | Manages snapshots and Btrfs maintenance                    |
| **Edit repositories**           | pace, to turn package repositories on or off               |
| **Merge configuration updates** | The app's own merge dialog, see below                      |

**Merge configuration updates** opens no other program. **Open** shows the
dialog **Configuration Files to Merge**, the same one as on
[Home](home.md): it compares each `.pacnew` and `.pacsave` file with the
file in use and queues what you pick. With no such file it says **Nothing
left to merge.** While meld is installed, the row's **⋮** menu holds **Open
in meld**, which runs Garuda's merge script in a terminal window.

**Refresh Chaotic-AUR mirrors** ranks the Chaotic-AUR mirrors by speed in
the background. While it works, the row says **Testing the mirrors. This
takes up to five minutes. The Console opens when the new list is ready.**
In place of its button it shows how long the ranking has run, and **Stop
Ranking** ends it and leaves the list as it is. You can use the other pages
meanwhile. When it is done, the app asks for your password and saves the new
list to `/etc/pacman.d/chaotic-mirrorlist`. The old list is kept as
`/etc/pacman.d/chaotic-mirrorlist.bak`.

### When a tool does not start

A red note at the top of the page says what went wrong, with the system's
own reason where it gave one. **Dismiss** on the note removes it.

| Note                                                                                 | What to do                                                                |
| ------------------------------------------------------------------------------------ | ------------------------------------------------------------------------- |
| The name of the row and **could not be started because it is not installed**         | Install the tool's package again                                          |
| The name of the row and **could not be started because this account may not run it** | Check the rights of the program                                           |
| The name of the row, **could not be started** and a reason                           | Read the reason. Reinstall the tool's package when its program is damaged |
| **Ranking the Chaotic-AUR mirrors took longer than five minutes**                    | Try again later, or with a faster connection                              |
| **The ranking program rate-mirrors could not be started**                            | Reinstall the package `rate-mirrors`                                      |
| **Ranking the Chaotic-AUR mirrors failed**                                           | Check your internet connection and click the button again                 |
| **Ranking gave no usable list of mirrors**                                           | Try again. The list on disk is unchanged                                  |

In every case the Chaotic-AUR mirrorlist stays as it was. The reason is
also in the log file, see [Settings and About](settings.md).

## Reset application settings

**Reset Settings** puts the settings of applications back to Garuda's
defaults from `/etc/skel`. Only applications whose defaults exist on your
system are listed.

1. Tick the applications, for example **Fish** or **Kvantum**. Under each
   name, **Replaces** names the files of your home it resets. A long list
   ends in "…". Point at the row to read all of it.
2. Click **Reset Selected…**.
3. Read the list of files in **Reset 2 Settings?** (the number is how many
   you ticked) and click **Reset**. The list holds only the files that
   differ from Garuda's defaults. A file your home lacks is marked `(new)`.

![The question before a reset, with the file of the home that gets replaced](images/maintenance-reset.png)

Your current files are not lost. Each one is renamed first, to the old name
plus `.bak-` and the local date and time, for example
`~/.config/fish/config.fish.bak-20261009-153012`. A note above the list
counts the files when the reset is done, the new ones apart, as in
**Reset 2 files (2 new).**, or names the applications it could not reset.
A file that equals Garuda's default already, permissions included, is left
as it is, without a backup. When every file equals its default, no question
opens and the note says **Nothing to reset**.

When the system has no Garuda defaults, the tab shows **No default
settings found**. When the list of what can be reset is damaged or missing, it
shows **The default settings could not be read** with the reason.

## Repair a broken system

**Repairs** runs Garuda's repair tools. They run in the **Console**, where
they can ask their questions. All but **System health check** need your
password.

| Row                                | Runs                                 |
| ---------------------------------- | ------------------------------------ |
| **System health check**            | `garuda-health`                      |
| **Repair system health**           | `garuda-health --fix`                |
| **Reset package manager settings** | `garuda-update remote fix`           |
| **Reset keyring**                  | `garuda-update remote keyring`       |
| **Full reset**                     | `garuda-update remote fullfix`       |
| **Reset audio**                    | `garuda-update remote reset-audio`   |
| **Reset Snapper**                  | `garuda-update remote reset-snapper` |
| **Reinstall packages**             | `garuda-update remote reinstall`     |

`garuda-health` ends with exit code 1 when it finds something. The
**Console** then shows its report and the note `exit code 1: garuda-health
found something, see its report`, and the step counts as done. Any other
exit code fails the step. So does exit code 1 after a Python traceback,
because then `garuda-health` crashed instead of finishing its check.

**Reset audio** resets the audio settings of the account you are logged in
with. The app passes that account's user ID to the script as `PKEXEC_UID`.
When the script still cannot tell whose audio to reset, it prints `Could
not detect sudo user.` and ends without the reset. The step then fails
with the note `fails when the script finds no user to reset the audio of`,
even though the script ended with exit code 0.

> **Warning:** **Full reset** and **Reinstall packages** reinstall every
> package. This takes a long time and downloads a large amount of data.

**Reset package manager settings**, **Full reset**, **Reset audio**,
**Reset Snapper** and **Reinstall packages** ask first. The question says
what is lost, for example that **Reset Snapper** deletes every snapshot.
The button with the repair's name runs it. **Cancel** or `Esc` leaves
the system as it is.

Every row is shown. A row whose program is missing is greyed out and says what
it needs, for example **Needs garuda-update**. One note above the rows names
every missing package, `garuda-health`, `garuda-update` or both, and offers to
install them all with one button, for example **Install garuda-health,
garuda-update**. The installation starts at once in the Console and asks for
your password. The rows unlock once it is done.

## See also

- [Review and apply changes](applying.md)
- [The Console](console.md)
- [The command line](cli.md)
