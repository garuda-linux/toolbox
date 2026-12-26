# Packages

**Packages** lists every package your system can install and every package that
is installed. If you only want to browse for apps, [App Catalog](discover.md) is
easier to read.

## Find a package

Type a name or a word of the description in **Search packages**. The buttons
above the list choose which packages it shows. **Explicit** is chosen at first:

| Button        | Packages                                                                                 |
| ------------- | ---------------------------------------------------------------------------------------- |
| **Explicit**  | Packages that were installed on purpose, not only because another one needs them         |
| **Installed** | Everything that is installed                                                             |
| **Updates**   | Installed packages with a newer version                                                  |
| **Orphans**   | Packages that came with another one and are no longer needed                             |
| **Optional**  | Packages that only add an extra feature to another one                                   |
| **All**       | Everything in the [repositories](https://wiki.archlinux.org/title/Official_repositories) |
| **AUR**       | Packages from the AUR, if you have [turned them on](#packages-from-the-aur)              |

While you search, the package whose name fits best comes first. If only the AUR
has a match, a link below the empty list leads to it.

Click a package to see its details, such as its size, its website, its files and
what it depends on. Click another package in the details to go to it, and press
`Esc` to go back. The × at the top right closes the details.

![The Packages page with the details of gimp beside the list](images/packages-details.png)

> [!NOTE]
> The list is as new as your last system update. If a package seems outdated,
> [update the system](maintenance.md#update-and-clean-up) first.

## Install a package

1. Click the package.
2. Click **Install** in its details.
3. [Apply your changes](applying.md).

If the package conflicts with an installed one, a message names both. Remove the
other package first.

If the installation fails with `failed retrieving file` or `404`, your package
lists are older than the server. Click **Update the System and Try Again** in
the Console. If the same run also removes packages, or if a build needs the
missing file, the button is **Update Now** and only updates the system. Start
the changes again afterwards. Changes in the queue are still there.

## Remove a package

1. Click the package, then **Remove…**.
2. A question lists the other packages that will be removed as well, because
   nothing else needs them. Click **Queue Removal**.
3. [Apply your changes](applying.md).

> [!WARNING]
> The system-wide settings of the package are deleted too. Files in your home
> folder are kept.

If other installed packages need the package, a message names them and the
package stays installed. Remove those packages first.

A package that your system needs to work is not removed.

## Packages from the AUR

The [Arch User
Repository](https://wiki.archlinux.org/title/Arch_User_Repository) (AUR) holds
build scripts that anyone can share. The package is built on your computer from
such a script.

> [!WARNING]
> Nobody at Garuda or Arch checks these scripts. A bad one can harm your system.
> Only build a package if you trust its build files.

To use the AUR, turn on **Show AUR packages** in [Settings](settings.md). The
first time you open the **AUR** list, about 14 MB are downloaded.

1. Click the package, then **Install…**.
2. Click **Queue the Build** in the question.
3. [Apply your changes](applying.md).
4. The Console shows the build files. Read them and click **Build Package**, or
   **Stop** to cancel. See [Answer a review of an AUR
   build](console.md#answer-a-review-of-an-aur-build).

![The queued AUR build in the list of changes, with its build note and the Packages row](images/packages-aur-build.png)

If the build fails, nothing is installed. If the package was meant to replace
another one, the old package is kept.

![The Console waiting for the review of an AUR build, with Build Package beside its hint](images/packages-aur-review.png)

> [!NOTE]
> The Console only shows the build files. It does not show the program that the
> build downloads.

Updates of AUR packages show on [Home](home.md#update-aur-packages). An AUR
package is removed like any other package.

If **Apply** stays greyed out, see [Apply waits for a build
order](troubleshooting.md#apply-waits-for-a-build-order).

### Install from the AUR on the command line

`garuda-toolbox packages install --aur` shows the build files and asks before it
builds. Type `y` to continue. `garuda-toolbox update --aur` updates the system
and the AUR packages, and asks once for all of them.

> [!NOTE]
> Both commands always ask, also with `--yes`. They do not work in a script.

## Use the command line

```console
$ garuda-toolbox packages search editor
$ garuda-toolbox packages show gimp
$ garuda-toolbox packages install gimp
$ garuda-toolbox packages remove gimp
$ garuda-toolbox packages install --aur octopi-git
```

## Use the keyboard

| Key          | What it does                                       |
| ------------ | -------------------------------------------------- |
| `Tab`        | Moves between the search, the list and the details |
| `Up`, `Down` | Moves through the list                             |
| `Enter`      | Opens the details                                  |
| `Esc`        | Goes back one package, then closes the details     |
| `F5`         | Reads the packages again                           |

## If a repository could not be read

If a message above the list names a repository, its package list is missing or
damaged. This happens, for example, if a hotel network answered with its login
page during an update. Check your internet connection and run
`sudo pacman -Syyu` in a terminal, which downloads every list again and updates
the system.

## See also

- [App Catalog](discover.md)
- [Maintenance](maintenance.md)
- [Review and apply changes](applying.md)
- [pacman](https://wiki.archlinux.org/title/Pacman) in the ArchWiki
