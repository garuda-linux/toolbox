# Home and system status

**Home** opens first. Under the greeting a line says how many things need
your attention, or **Everything is fine**, and when the last update ran.

Below it, four tiles show the system's figures. Each has a mark: a green
tick while the figure is fine, a yellow warning when it needs a look, and
a grey mark while it is not read yet or its check could not run (the tile
then says **Not known**).

| Tile            | Shows                                                                                                   | Needs a look when               | Opens                         |
| --------------- | ------------------------------------------------------------------------------------------------------- | ------------------------------- | ----------------------------- |
| **Updates**     | **Up to date**, or how many updates of the repositories and the AUR are available                       | Any update is available         | **Maintenance** → **Common**  |
| **Disk**        | The free space on `/`                                                                                   | The space is low, see below     | **Maintenance** → **Common**  |
| **Health**      | **No problems**, **Warnings** or **Problems found** of `garuda-health`, or **Not installed** without it | `garuda-health` found something | **Maintenance** → **Repairs** |
| **Last update** | **Today**, **Yesterday** or how many days ago                                                           | It is more than 14 days ago     | **Maintenance** → **Common**  |

**Last update** counts from the last full system upgrade that pacman
finished, such as `pacman -Syu` or **Update Now**. Installing, removing or
upgrading single packages, for example with `pacman -U`, does not count.
An update that lies in the future, as a wrong clock writes it, gives **Not
known** and no reminder to restart.

Click a tile, or focus it with `Tab` and press `Enter` or `Space`, to open
the tab that acts on it.

**System Status** lists only what needs your attention. When nothing
does, a card says how many checks passed and names them.

![The Home page with the stat tiles, System status, News and Next steps](images/home.png)

## Status cards

Each card has one button at its right. The update cards have more buttons under
their text, and **Configuration Files to Merge** has a **⋮** menu beside its
button while meld is installed. In a narrow window the button at the right sits
under the text.

| Card                                                                 | Shown when                                                                         | Buttons                                                                                    |
| -------------------------------------------------------------------- | ---------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------ |
| **2 updates available**                                              | The repositories have newer packages (`checkupdates`)                              | **Update Now**, **Queue Update**, then **Don't Update** to take it back, **Show Packages** |
| **One AUR update available**                                         | AUR packages have newer versions (`paru -Qua`)                                     | **Update in Console**, **Show Packages**                                                   |
| **The last update is overdue**                                       | The last update is more than 14 days old, no updates known                         | **Update Now**                                                                             |
| **Configuration Files to Merge**                                     | `.pacnew` or `.pacsave` files wait (`pacdiff -o`)                                  | **Review…**, in **⋮** **Open in meld**                                                     |
| **Disk space is low**                                                | Less than a tenth of `/` is free, or less than 10 GB                               | **Open Maintenance**                                                                       |
| **A service failed**                                                 | A system service stopped with an error, named in the card                          | **Show in Services**, which lists the failed ones                                          |
| **Orphans and Package Cache**                                        | A package is no longer needed, or over 5 GB of the package cache can be freed      | **Queue Clean-up**, then **Don't Clean Up** to take it back                                |
| **garuda-health found warnings** or **garuda-health found problems** | `garuda-health` reports LOW issues (warnings), or HIGH or CRITICAL ones (problems) | **Fix**, or **Show in Console** when it cannot fix them                                    |
| **Restart to finish the update**                                     | A full system update finished after the computer started                           | **Restart…** asks first, then restarts                                                     |

On a disk of 100 GB or less the limit is a tenth of it, and on a bigger
disk it is 10 GB. **Queue Clean-up** queues removing the orphans, if
there are any, and cleaning the package cache, as
[Maintenance](maintenance.md) does. They run with your other changes
after you review them. The size on the card
is what cleaning the cache frees, not the size of the whole cache. It
leaves out interrupted downloads, which only root can measure.

The restart goes through the system's login service. It may ask for a
password, for example when other users are logged in.

## Merge configuration files

When an update brings a new version of a configuration file you edited,
pacman keeps your file and saves the new one beside it as `.pacnew`. When
it removes or replaces a file you edited, it keeps your version as
`.pacsave`. Home lists these copies under **Configuration files to
merge**.

1. Click **Review…**. The dialog shows the file in use under **Current
   File** and the copy beside it under **New File** (**Saved File** for a
   `.pacsave`). Lines that are the same in both stand in both columns.
1. For each change, click the side to keep: the left one keeps the
   current lines, the right one takes the lines of the copy. Every change
   starts at the left side. The chosen side carries the mark and a bar in
   the accent colour. **Keep All** and **Take All** pick one side for every
   change of the file. In a narrow window a dropdown above the columns
   shows the files in place of the list.
1. To change the merged text by hand, click **Edit Result…**. **Back**
   returns to the two columns. Your text stays while the dialog is open,
   also when you show another file.
1. Click **Queue the Merge**.
1. Apply your changes.

With the keyboard, `Tab` moves from change to change and the arrow keys
move the pick to the other side.

**Queue the Merge** with every change at the left side keeps the file in
use as it is and removes the copy.

Closing the dialog asks **Discard Your Edits?** while it holds a text you
edited and did not queue. Quitting the app asks too.

A queued file shows **queued** in the list. **Unqueue** removes it from
the queue.

| Copy                             | Actions                                                         |
| -------------------------------- | --------------------------------------------------------------- |
| Same as the file in use          | **Remove the Copy**                                             |
| File in use is gone              | **Use New File** or **Restore Saved File**, **Remove the Copy** |
| Older save (`.pacsave.1` and up) | **Remove the Copy**                                             |

Files only root may read, such as `/etc/sudoers`, ask for your password.
The dialog leaves out copies of files that hold secrets, such as
`/etc/shadow.pacnew`. Merge those in a terminal, or with **⋮** → **Open
in meld** on the card, which shows while meld is installed.

> **Note:** Where snapper is set up, the app takes a snapshot of `/`
> first. It keeps the old file in `/var/lib/garuda-toolbox/backups`.

To merge from a terminal, see `garuda-toolbox merges` in
[Command line](cli.md).

## See which packages will be updated

Click **Show Packages** on either update card. **Pending Updates** lists every
package with the installed and the new
version, for example `linux-zen` with `6.13.8.zen1-1 → 6.14.1.zen1-1`.
Repository packages come first. Packages from the AUR follow and are
marked **AUR**.

The list is as fresh as the last check. Click **Read Again** beside
**System Status** to renew it.

## Update AUR packages

Packages of the AUR (Arch User Repository) are built from scripts its
users share, not taken from Garuda Linux's repositories.

**Update in Console** builds the outdated AUR packages as your user when the
build folder is accepted. The button says **Reading** while their build
orders are read, then the Console shows their build files and waits for
**Build Package**, as in [Packages from the AUR](packages.md#packages-from-the-aur).
On a setup that cannot use that path, it runs `paru -Sua` in the Console's
terminal instead. paru shows the build files and asks its questions there.
You can review the changes and answer them in the terminal or in an editor
that paru opens.

## When a check fails

A message says how many checks could not run, for example **One check could not
run, so its result is missing.**, and the card of passed checks does not show.
The tile of that check says **Not known**, as **Updates** does without a
network. **Show Details** names each check with the reason the system gave, and
**Read Again** runs the checks once more. When the status as a whole could not
be read, the message reads **The update check failed.** instead.

## When the status is checked

- When the app starts.
- After every apply, successful or not.
- With **Read Again** beside **System Status**, or `F5`.
- Every hour while the app runs. Change this under **Settings** → **Time
  between checks**, or turn **Check for updates automatically** off.

Each check downloads the package lists into a temporary folder and asks
the AUR, so it needs the network. It never changes the installed system.

The tiles under the greeting, the disk, the services and the clean-up are
read again at the same times, and also when [Packages](packages.md)
reads its list again.

## News

**News** lists the four newest posts of Garuda Linux's forum
announcements and Arch Linux's news in one list, newest first. Each post
has its day and its source, **Garuda** or **Arch**. A post that asks you
to do something by hand around an update is marked **Manual step**: on
Arch the posts whose title says "manual intervention", on Garuda the
posts of the forum's Maintenance announcements.

Click a title to open the post in your browser. **Garuda forum** and **Arch
news** beside the heading open all posts of each site. The app asks each site at
most every six hours and keeps its posts, so they show without a network too.

## Next steps

Below the news, **Next Steps** offers up to three cards on one line. It
takes them in this order and shows the first three that apply:

1. **Review Changes**, while changes wait.
1. **Setup Assistant**, until you have gone through it once. A live system
   never shows it.
1. **Maintenance**.
1. **Diagnostics**.

With changes waiting and the Setup Assistant still to do,
**Diagnostics** is left out. With neither, only **Maintenance** and
**Diagnostics** show. In a narrow window the cards wrap onto more lines.
Every other page is in the sidebar. The links to Garuda Linux's websites
and community are on **About**.

**Recently Used** shows the last three pages you opened. Click one to go
back to it.

## Notifications

When an apply finishes while the window is not in front, a desktop
notification says whether it worked. When steps had nothing to do, and in test
mode, it says the same as the Console, such as **Nothing needed to change** or
**Test mode: nothing was changed**.

## On the live ISO

Started from the live ISO, Home shows **Live System** instead of the
status:

- **Install Garuda Linux** → **Start Installer** opens the installer. It
  asks for your password. When the installer cannot start, a red note
  above the cards says **The installer could not start:** with the reason.
- When the live system's tools could not be looked for, a message says
  so above the cards. **Read Again** looks once more.
- **Repair an Installed System** → **Open in Console** asks for your
  password and opens a root shell inside the Garuda Linux installed on
  this computer, in the Console. Repair what you need there, for example
  reinstall a package or update GRUB. Type `exit` to leave it.

The sidebar of the live ISO also has **Boot Repair**, which installs GRUB or
systemd-boot again, or builds the boot files again, without a shell. See
[Boot Repair](boot-repair.md).
