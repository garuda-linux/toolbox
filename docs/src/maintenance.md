# Maintenance

**Maintenance** updates and cleans up the system, resets the settings of apps
and repairs common problems.

![The Maintenance page with the Package care rows and their Run now buttons](images/maintenance-common.png)

## Update and clean up

The tasks are under **Package Care** on the **Common** tab:

| Task                       | What it does                                                                                                     |
| -------------------------- | ---------------------------------------------------------------------------------------------------------------- |
| **Update system**          | Installs the newest version of every package                                                                     |
| **Remove orphans**         | Removes packages that came with another one and are not needed any more                                          |
| **Clean package cache**    | Deletes old downloads. The newest version of each installed package is kept.                                     |
| **Refresh keyring**        | Downloads the newest [signing keys](https://wiki.archlinux.org/title/Pacman/Package_signing) of the repositories |
| **Remove the pacman lock** | Removes a lock that an interrupted update left behind                                                            |

Click **Run Now** to start a task at once. To run it together with other
changes, choose **Queue** in its **⋮** menu and [apply your
changes](applying.md) later.

> [!TIP]
> Update regularly and restart afterwards if [Home](home.md) asks you to. Always
> update the whole system. Updating single packages [is not
> supported](https://wiki.archlinux.org/title/System_maintenance#Partial_upgrades_are_unsupported).

> [!NOTE]
> After you have cleaned the package cache, it is harder to go back to an older
> version of a package. See [Downgrading
> packages](https://wiki.archlinux.org/title/Downgrading_packages).

If a button is greyed out, there is nothing to do, for example because there are
no orphans.

## Open a tool

The rows under **Tools** open other programs. If a program is missing, **Install
and Open…** installs it first.

| Tool                            | What it is for                                                                                                           |
| ------------------------------- | ------------------------------------------------------------------------------------------------------------------------ |
| **Refresh Arch mirrors**        | Chooses the fastest download servers of Arch Linux, see [Mirrors](https://wiki.archlinux.org/title/Mirrors)              |
| **Refresh Chaotic-AUR mirrors** | Finds the fastest servers of Chaotic-AUR. This takes up to five minutes. You can go on working.                          |
| **Btrfs Assistant**             | Manages [snapshots](https://wiki.archlinux.org/title/Snapper) of the system, which you can go back to after a bad update |
| **Edit repositories**           | Turns package repositories on or off                                                                                     |
| **Merge configuration updates** | Compares changed configuration files, see [Merge configuration files](home.md#merge-configuration-files)                 |

If a tool does not start, a red message says why. Usually it helps to install
its package again on [Packages](packages.md). If the mirrors cannot be tested,
check your internet connection. The old list stays in use.

## Reset the settings of an app

If an app behaves strangely, you can put its settings back to the defaults of
Garuda Linux.

1. Open the **Reset Settings** tab and tick the apps.
2. Click **Reset Selected…**. A dialog lists the files that will be replaced.
3. Click **Reset**.

![The question before a reset, with the file of the home that gets replaced](images/maintenance-reset.png)

> [!NOTE]
> Your old files are kept beside the new ones, with `.bak-` and the date in
> their name. To go back, rename the old file.

If the tab says **No default settings found**, the system has no Garuda
defaults. This is the case on other Arch based systems.

## Repair the system

The **Repairs** tab runs the repair tools of Garuda Linux. Begin with **System
health check**, which only looks for problems and changes nothing.

![The Repairs tab with one row for each repair](images/maintenance-repairs.png)

| Repair                             | Use it if                                                           |
| ---------------------------------- | ------------------------------------------------------------------- |
| **System health check**            | You want to know whether something is wrong.                        |
| **Repair system health**           | The health check has found something.                               |
| **Reset package manager settings** | Updates fail because of the repositories or the settings of pacman. |
| **Reset keyring**                  | Updates fail with a message about a signature or a key.             |
| **Reset audio**                    | There is no sound, or it is distorted.                              |
| **Reset Snapper**                  | Snapshots do not work any more.                                     |
| **Reinstall packages**             | Files of the system are missing or damaged.                         |
| **Full reset**                     | Nothing else has helped.                                            |

> [!WARNING]
> **Reset Snapper** deletes all your snapshots. This cannot be undone.

> [!NOTE]
> **Full reset** and **Reinstall packages** download every package again. This
> takes a long time.

If a repair is greyed out, a program is missing. Click the **Install** button
above the rows.

## See also

- [Home and system status](home.md)
- [Troubleshooting](troubleshooting.md)
- In the ArchWiki: [System
  maintenance](https://wiki.archlinux.org/title/System_maintenance),
  [pacman](https://wiki.archlinux.org/title/Pacman),
  [Btrfs](https://wiki.archlinux.org/title/Btrfs)
