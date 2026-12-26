# Command palette and shortcuts

The command palette finds pages, commands, settings, services, configuration
files, maintenance tasks, pages of this guide, apps and packages.

![The open command palette listing pages and commands](images/palette-open.png)

## Find something

1. Press `Ctrl+k`, or click **Search** at the top of the sidebar.
2. Type a part of the name, or a word that describes it. For example, `sound`
   finds **Reset audio** and `password` finds the page **Users**.
3. Choose an entry with the arrow keys and press `Enter`, or click it.

Press `Esc` to close the palette.

| Entry                                 | What happens                                                          |
| ------------------------------------- | --------------------------------------------------------------------- |
| A page                                | The page opens.                                                       |
| A maintenance task                    | [Maintenance](maintenance.md) opens on the tab with the task.         |
| A setting                             | Its page opens, with a search for the setting where the page has one. |
| A service                             | [Services](services.md) opens with a search for the service.          |
| A configuration file                  | [Config Files](config-files.md) opens with a search for the file.     |
| A page of this guide                  | The **User Guide** opens at the page.                                 |
| An app                                | [App Catalog](discover.md) opens with the app.                        |
| A package                             | [Packages](packages.md) opens with the package.                       |
| A command, such as **Toggle Console** | The command runs at once.                                             |

Each group shows its best five entries. **Show All** shows the rest.

> [!TIP]
> Packages from the AUR are only found while **Show AUR packages** is on in
> [Settings](settings.md).

## Keyboard shortcuts

These keys work on every page:

| Shortcut                              | What it does                                            |
| ------------------------------------- | ------------------------------------------------------- |
| `Ctrl+k`                              | Opens the command palette                               |
| `Ctrl+Enter`                          | Applies the queued changes                              |
| `Ctrl+f`                              | Goes to the search field of the page                    |
| `Ctrl+1` to `Ctrl+9`                  | Opens one of the first nine pages                       |
| `Ctrl+b`                              | Collapses or expands the sidebar                        |
| `Ctrl+j`                              | Opens or closes the [Console](console.md)               |
| `F1`                                  | Opens this guide at the page                            |
| `F5`                                  | Reads the page again                                    |
| `Ctrl+Shift+,`                        | Opens [Settings](settings.md)                           |
| `Ctrl++`, `Ctrl+-`                    | Makes everything larger or smaller                      |
| `Ctrl+0`                              | Goes back to the normal size                            |
| `Ctrl+q`                              | Quits the app. Queued changes are kept.                 |
| `Page Up`, `Page Down`, `Home`, `End` | Scrolls the page, or the dialog over it                 |
| `Esc`                                 | Closes a dialog, the details of an entry or the Console |

The [Setup Assistant](setup-assistant.md) has two more keys, `Alt+Right` for the
next step and `Alt+Left` for the previous one. `Ctrl+Enter` does nothing there
and on [Boot Repair](boot-repair.md), since both have their own buttons.

> [!NOTE]
> While you type in the terminal of the Console, most keys go to the running
> program. Press `Ctrl+Tab` to leave the terminal first.

## Use the menu

The **Menu** button beside the search field of the sidebar offers the same
commands for the mouse:

| Menu         | Entries                                                                                        |
| ------------ | ---------------------------------------------------------------------------------------------- |
| **File**     | **Review and Apply…**, **Clear Queue…**, **Quit**                                              |
| **View**     | **Expanded Sidebar**, **Console**, **Zoom In**, **Zoom Out**, **Reset Zoom**                   |
| **Go**       | **Search This Page**, **Command Palette** and the pages                                        |
| **Settings** | **Configure Garuda Toolbox…**                                                                  |
| **Help**     | **Help for This Page**, **Garuda Toolbox Handbook**, **Report Bug…**, **About Garuda Toolbox** |

On [KDE Plasma](https://wiki.archlinux.org/title/KDE), the menu also shows in
the **Global Menu** widget, if your panel has one.

## See also

- [The Console](console.md)
- [User guide](guide.md)
- [Settings and About](settings.md)
