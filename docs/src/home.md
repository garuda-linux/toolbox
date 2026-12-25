# Home and system status

**Home** shows whether your system needs attention. If everything is in order,
it says **Everything is fine**.

![The Home page with the stat tiles, System status, News and Next steps](images/home.png)

## Read the tiles

The four tiles at the top show the most important figures. A green tick means
fine, a yellow warning means the figure needs a look. Click a tile to open the
page that takes care of it.

| Tile            | Shows                                  | Needs a look when           |
| --------------- | -------------------------------------- | --------------------------- |
| **Updates**     | The number of available updates        | Any update is available     |
| **Disk**        | The free space on the system partition | The space is low, see below |
| **Health**      | The result of Garuda's health check    | The check found something   |
| **Last update** | How long ago the last full update was  | It is more than 14 days ago |

The space is low if less than a tenth of the disk or less than 10 GB is free.

> [!NOTE]
> Only full system updates count for **Last update**. Installing or upgrading a
> single package does not.

## Act on a status card

**System Status** lists what needs your attention, with a button for each entry:

| Card                                                                 | What you can do                                                                                 |
| -------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------- |
| **2 updates available**                                              | **Update Now** starts the update. **Queue Update** adds it to your other changes.               |
| **One AUR update available**                                         | **Update in Console** builds the new versions, see [Update AUR packages](#update-aur-packages). |
| **The last update is overdue**                                       | **Update Now** starts the update.                                                               |
| **Configuration files to merge**                                     | **Review…** compares the files, see [Merge configuration files](#merge-configuration-files).    |
| **Disk space is low**                                                | **Open Maintenance** opens the page with the clean-up tasks.                                    |
| **A service failed**                                                 | **Show in Services** lists the failed services.                                                 |
| **Orphans and Package Cache**                                        | **Queue Cleanup** removes packages that are no longer needed and old downloads.                 |
| **garuda-health found warnings** or **garuda-health found problems** | **Fix** repairs what it can. **Show in Console** shows the report.                              |
| **Restart to finish the update**                                     | **Restart…** asks first, then restarts the computer.                                            |

To see which packages have an update, click **Show Packages** on an update card.
The list shows the installed and the new version of each package.

## Update AUR packages

Packages from the [AUR](https://wiki.archlinux.org/title/Arch_User_Repository)
are built on your computer from scripts that other users share.

1. Click **Update in Console**.
2. Read the build files in the [Console](console.md).
3. Click **Build Package** to continue, or **Stop** to cancel.

> [!WARNING]
> Nobody at Garuda or Arch checks these scripts. Only build a package if you
> trust its build files.

## Merge configuration files

If an update brings a new version of a configuration file you have edited, your
file is kept and the new one is saved beside it with the ending `.pacnew`. If a
file you have edited is removed, your version is kept as `.pacsave`. See [Pacnew
and Pacsave](https://wiki.archlinux.org/title/Pacman/Pacnew_and_Pacsave) in the
ArchWiki.

1. Click **Review…** on the card **Configuration files to merge**. The dialog
   shows both versions side by side.
2. For each change, click the side you want to keep. **Keep All** and **Take
   All** choose one side for the whole file.
3. If neither side fits, click **Edit Result…** and change the text by hand.
4. Click **Queue the Merge**. The dialog stays open, so you can go on with the
   next file in the list.
5. Click **Done**, then [apply your changes](applying.md).

![The merge dialog with the current file beside the new one](images/home-merge.png)

If you do not need the new version, click **Remove the Copy** or queue the merge
without choosing anything. Your file then stays as it is.

If you close the dialog with choices that are not queued yet, a question asks
whether to drop them.

If Snapper is set up, a snapshot is made before the files are merged. If the
snapshot fails, the Console shows a warning and the files are merged anyway. The
previous version of each file is kept in `/var/lib/garuda-toolbox/backups/`.

> [!NOTE]
> Files with passwords, such as `/etc/shadow`, are left out. You have to merge
> them in a terminal. If the program meld is installed, **Open in meld** in the
> **⋮** menu can open them too.

## Read the news

**News** shows the newest posts of Garuda Linux and Arch Linux. Click a title to
open the post in your browser.

A post marked **Manual step** asks you to do something by hand. Read it before
you update.

## When the status is checked

The status is checked when the app starts, after every apply and once an hour.
To check it at any time, press `F5` or click **Read Again** beside **System
Status**. You can change the interval in
[Settings](settings.md#check-for-updates-less-or-more-often).

If a check fails, its tile says **Not known**. **Show Details** names the
reason. Most often there is no internet connection.

## Next steps

**Next Steps** offers pages that are useful next, such as the [Setup
Assistant](setup-assistant.md) on a fresh system. **Recently Used** shows the
last three pages you opened.

## On the live ISO

If you started the computer from the Garuda live ISO, **Home** shows other
cards:

| Card                           | What it does                                                                                 |
| ------------------------------ | -------------------------------------------------------------------------------------------- |
| **Install Garuda Linux**       | **Start Installer** opens the installer.                                                     |
| **Repair an Installed System** | **Open in Console** opens a root shell inside the installed system. Type `exit` to leave it. |

![The Home page of the live ISO with the installer and the repair shell](images/home-live.png)

> [!TIP]
> If the installed system no longer starts, try [Boot
> Repair](boot-repair.md) first. It does not need a shell.

## See also

- [Maintenance](maintenance.md)
- [Review and apply changes](applying.md)
- [System maintenance](https://wiki.archlinux.org/title/System_maintenance) in
  the ArchWiki
