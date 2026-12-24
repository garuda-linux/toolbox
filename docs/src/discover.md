# App Catalog

**App Catalog** finds and installs apps from the Arch wiki's application
lists: office programs, games, browsers and mail clients, media players,
science tools, security tools and utilities.

![The App Catalog page with its app list](images/discover.png)

## Browse a category

The chips above the list pick what it shows. **All** (picked when the page
opens) lists the apps of every category, each category under its own heading
with its icon and the number of its apps. A chip such as **Internet** or
**Multimedia** shows that category alone. The number on each chip counts the
apps your system can install.

Every row shows the app's icon, its name and up to two lines of its
description, with the **⋮** menu and a button at the right: **Install**, or
**Remove** for an app that says **Installed**. Point at a cut description to
read it whole. Click a row to open the app's details, see
[Open an app's details](#open-an-apps-details).

## Search

To find an app, type in **Search apps** at the top. The search looks at the
names, descriptions and package names of the apps the chosen chip shows. With
**All** it looks through every category, and the results show under the heading
of their category, for example Firefox under **Internet**. While you search, the
number on each chip counts its matches, and a chip still picks its category.
Clear the field to see the whole category again.

When nothing matches, the page says so, quotes your search text and
explains what the search looks at. When the picked category has no match
but others do, the page names the category and offers **Show All** with
the number of matches. It shows every category and keeps the search.

## Sort the list

**Sort by** at the right of the search field orders the apps within each
category.

| Choice             | Order                                                                    |
| ------------------ | ------------------------------------------------------------------------ |
| **Name**           | By name, upper and lower case mixed. This is how the page opens          |
| **Selected first** | Installed apps and apps queued for installation on top, the rest by name |

With **Selected first** an app moves to the top as soon as you queue it, and
back down when you queue its removal.

## Open an app's details

Click a row to open the app's details beside the list. With the keyboard,
select the row and press `Enter`. The details show the app's picture, its
name and its whole description, the packages it installs with the
repository of each, its website and the **Install** or **Remove** button.

- To close the details, press `Escape`. The list then takes the full width
  again. While the **Sort by** list or the list of queued changes is open,
  `Escape` closes only that.
- In a narrow window the details replace the list. Click **Back** or press
  `Escape` to show the list again.
- With the details open, `Up` and `Down` move to the next or previous app,
  and its details replace the open ones.

Beside the details a row shows only its icon, its name and one line of its
description. Its button and its **⋮** menu are in the details instead.

## Install or remove an app

1. Click **Install** or **Remove** on the row, or in the app's details.
   Nothing changes yet. The row says **Installs with Apply** or **Removes
   with Apply**.
2. Click **Unqueue** to take the change out of the queue. A removal that
   a queued build from the AUR needs stays until you take the build back, see
   [Packages](packages.md).
3. Apply the queue, see [Review and apply changes](applying.md).

When it worked, the rows follow the installed packages and the queue is
empty.

> **Note:** Removing an app also removes the dependencies nothing else
> needs. Click **Install** and apply to install it back.

## Open an app's website

With the list at full width, the **⋮** button of a row (**More for** and the
app's name) holds **Open Website**, which opens the site in your web browser.
With the keyboard, select the row and press the `Menu` key. The details of an
app hold **Open Website** too, under **Website**. Only `https` sites from the
app's list are opened.

## Use the keyboard

| Key             | What it does                                                                |
| --------------- | --------------------------------------------------------------------------- |
| `Tab`           | Moves between the search, the chips, the sort box, the list and the details |
| `Up` and `Down` | Move through the apps of one category, and the open details follow          |
| `Enter`         | Opens the selected app's details                                            |
| `Escape`        | Closes the details                                                          |
| `Space`         | Presses the selected app's button                                           |
| `Menu`          | Opens the selected app's menu                                               |

## Why some apps are missing

The page only shows apps your system can install: packages the
repositories in `/etc/pacman.conf` offer, plus anything already installed,
so you can still remove it. Categories without such apps are hidden.

- Some apps come from the Chaotic-AUR repository that Garuda Linux
  enables, for example `brave-bin`. On other Arch based systems without it
  they are hidden.
- The list comes from the package databases as pacman last downloaded
  them. After you add a repository, update the system once (see
  [Maintenance](maintenance.md)) to see its apps here.
- When several apps of the wiki lists install the same package (the
  LibreOffice programs all come from one package), the list keeps one row
  for it.
- On a system without pacman databases the app cannot tell, so every app
  shows. When the installed packages cannot be read, a message above the
  list says so. No row then shows what is installed, and installing an
  app that is installed changes nothing.
- An app whose removal would also remove a package the system needs
  stays installed. A message above the list names that package, until you
  dismiss it, queue another app, leave the page or take back the change
  behind it.

## Where the icons come from

A row shows the icon your icon theme has for the package. When the theme has
none, it shows the picture from the AppStream data of the repositories (the
`archlinux-appstream-data` package), and otherwise a generic package icon.

## See also

- [Gaming](gaming.md)
- [Components](components.md)
- [Review and apply changes](applying.md)
- [Maintenance](maintenance.md)
- [The command line](cli.md)
