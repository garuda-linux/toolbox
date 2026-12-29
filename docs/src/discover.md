# App Catalog

**App Catalog** offers a selection of apps, sorted by category. If you are
looking for a certain package instead, use [Packages](packages.md).

![The App Catalog page with its app list](images/discover.png)

## Find an app

- Click a category above the list, such as **Internet** or **Multimedia**.
  **All** shows every category.
- Type in **Search apps** to search by name or description. If the category has
  no match, **Show All** searches the others.
- Choose **Selected first** under **Sort by** to see installed apps at the top.

Click an app to see its version, its description, its packages and its website.
Press `Esc` or click **Close the Details** to close them.

## Install or remove an app

1. Click **Install** or **Remove**.
2. [Apply your changes](applying.md).

Until you apply, **Unqueue** takes the change back.

> [!NOTE]
> If you remove an app, the packages that only this app needed are removed as
> well.

## Why some apps are missing

The page only shows apps that your system can install or that are installed
already.

- Some apps, such as Brave, come from
  [Chaotic-AUR](https://wiki.archlinux.org/title/Unofficial_user_repositories#chaotic-aur).
  Garuda Linux has this repository turned on, other systems may not.
- If you have just added a repository, [update the
  system](maintenance.md#update-and-clean-up) once to see its apps.
- Apps that come in one package share one row, such as the programs of
  [LibreOffice](https://wiki.archlinux.org/title/LibreOffice).

If an app is not in the catalog at all, search for it on
[Packages](packages.md).

## Use the keyboard

| Key          | What it does                                                       |
| ------------ | ------------------------------------------------------------------ |
| `Tab`        | Moves between the search, the categories, the list and the details |
| `Up`, `Down` | Moves through the list                                             |
| `Enter`      | Opens the details                                                  |
| `Space`      | Installs, removes or takes back                                    |
| `Menu`       | Opens the menu of the app                                          |
| `Esc`        | Closes the details                                                 |

## See also

- [Packages](packages.md)
- [Gaming](gaming.md)
- [Setup Assistant](setup-assistant.md)
- [List of applications](https://wiki.archlinux.org/title/List_of_applications)
  in the ArchWiki
