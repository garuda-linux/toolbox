# Command palette and shortcuts

The command palette finds pages, commands, Maintenance operations, the
apps of **App Catalog** and the packages of the repositories and the AUR,
so you can reach them with the keyboard alone.

![The open command palette listing pages and commands](images/palette-open.png)

## Find something with the command palette

1. Press `Ctrl+k`, or click **Search** at the top of the sidebar, and type.
2. Move to the entry you want with the `Up` and `Down` keys and press
   `Enter`, or click it.

Press `Esc` to close the palette without choosing.

With no text, the palette lists the pages and commands. Once you type, an
entry shows when its name holds the text, an app or a package also when its
description does. Upper and lower case do not matter. Each group shows its
best five entries: an exact name first, then names that start with the text,
then names that hold it, then entries found by their description. The group
with the best entry comes first. A group with more ends with **Show All**: for
apps and packages it opens their page searched for the text, for the others it
shows the whole group in the palette. When nothing fits, it says **Nothing found**.

Packages are read when the palette opens, so the first look may take a
moment. AUR packages show only while the AUR is turned on in **Settings**.

### What an entry does

| Entry                   | Shown at the right                           | Choosing it                                               |
| ----------------------- | -------------------------------------------- | --------------------------------------------------------- |
| A page, such as Kernels | its shortcut, if any                         | Opens the page                                            |
| A command               | its shortcut, if any                         | Runs it, see below                                        |
| A Maintenance operation | **Maintenance** and tab                      | Opens **Maintenance** on the tab that holds the operation |
| An app, such as Firefox | its category, such as Internet               | Opens **App Catalog** with the app on top                 |
| A package               | its repository, and **Installed** when it is | Opens the package on **Packages**                         |
| An AUR package          | **AUR**, and **Installed** when it is        | Opens the package on **Packages**                         |

The commands are **Apply Changes**, **Review Changes** (only while changes
wait), **Search This Page**, **Help for This Page**, **Report Bug…**,
**Toggle Sidebar**, **Toggle Console**, **Zoom In**, **Zoom Out**, **Reset
Zoom** and **Quit**. They run at once, as their shortcut would. **Report
Bug…** opens the browser. Pages, operations, apps and packages only open. They
never change anything by themselves.

### Keys in the palette

| Key             | Does                                  |
| --------------- | ------------------------------------- |
| `Up`, `Down`    | Moves one entry, wrapping at the ends |
| `Enter`         | Takes the marked entry                |
| `Esc`, `Ctrl+k` | Closes the palette                    |

## Keyboard shortcuts

These keys work on every page, except `Ctrl+Enter` on the **Setup Assistant** and
on **Boot Repair**.

| Shortcut               | Does                                                  |
| ---------------------- | ----------------------------------------------------- |
| `Ctrl+k`               | Opens the command palette                             |
| `Ctrl+Enter`           | Applies the queued changes                            |
| `Ctrl+b`               | Shows or hides the page names in the sidebar          |
| `Ctrl+j`               | Shows or hides the **Console**                        |
| `Ctrl+f`               | Puts the cursor into the search of the open page      |
| `Ctrl+1` to `Ctrl+9`   | Opens the first nine pages of the sidebar             |
| `F5`                   | Reads the open page again, as its **Read Again** does |
| `F1`                   | Opens the [User guide](guide.md) on the open page     |
| `Ctrl+Shift+,`         | Opens **Settings**                                    |
| `Ctrl++`, `Ctrl+=`     | Shows everything in the window larger, up to 150 %    |
| `Ctrl+-`               | Shows everything in the window smaller, down to 80 %  |
| `Ctrl+0`               | Shows everything at its normal size again             |
| `Ctrl+q`               | Quits the app. Queued changes are kept                |
| `Ctrl+Tab`             | Leaves the terminal in the **Console**                |
| `Page Up`, `Page Down` | Scrolls the open page by almost one window            |
| `Home`, `End`          | Scrolls to the start or the end of the open page      |

In the sidebar, `Tab` stops at the open page. `Up`, `Down`, `Home` and
`End` move to another one, and `Enter` opens it.

`F5` does nothing on a page without **Read Again**. The zoom is kept for
the next start.

While a dialog is open, only the zoom keys and `Ctrl+q` work, so no key
applies changes or opens another page behind it. The same holds for the open
command palette, which `Ctrl+k` closes again.

`Page Up`, `Page Down`, `Home` and `End` do not scroll the page while a text
field, an open menu or a dialog has the keyboard. With the keyboard in the
list of queued changes they scroll that list. In a list or a row of chips,
`Home` and `End` go to its first or last entry instead. On App Catalog and
Packages with the details open, the keys scroll the side that has the keyboard
focus, else the list.

> **Note:** While the terminal of the **Console** has the keyboard focus,
> keys go to the running program instead, because an editor that runs there
> needs them. `Ctrl+1` to `Ctrl+9` still work, and `Ctrl+Shift+c` and
> `Ctrl+Shift+v` [copy and paste](console.md#answer-a-program). For the others
> press `Ctrl+Tab` first to leave the terminal.

The **Setup Assistant** and **Boot Repair** do not show the queued changes, so
`Ctrl+Enter` does nothing there and the palette leaves out **Apply Changes**. A
repair on **Boot Repair** runs from its own buttons. On the **Setup Assistant**, the
**Summary** step applies the changes with **Review and Apply**, see
[Check the summary and apply](setup-assistant.md#check-the-summary-and-apply).
The **Setup Assistant** has two more keys: `Alt+Right` goes to the next step and
`Alt+Left` goes back.

## Use the global menu on Plasma

On Plasma, the window also offers its commands as a global menu. It shows
where Plasma shows application menus: behind the application menu button
of the title bar, or in a **Global Menu** widget on a panel. Other desktops
show no global menu.

The same entries, without the list of pages, are in the window itself:
click the **Menu** button beside the search field of the sidebar. The
collapsed sidebar has no **Menu** button, expand it first.

| Menu         | Entries                                                                                        |
| ------------ | ---------------------------------------------------------------------------------------------- |
| **File**     | **Review and Apply…**, **Remove All Changes…**, **Quit**                                       |
| **View**     | **Expanded Sidebar**, **Console**, **Zoom In**, **Zoom Out**, **Reset Zoom**                   |
| **Go**       | **Search This Page**, **Command Palette**, then the pages of the sidebar                       |
| **Settings** | **Configure Garuda Toolbox…**, which opens **Settings**                                        |
| **Help**     | **Help for This Page**, **Garuda Toolbox Handbook**, **Report Bug…**, **About Garuda Toolbox** |

**Review and Apply…** opens the list of queued changes. Click **Apply**
there to apply them. No menu entry applies changes by itself, because any
program of your session can choose a menu entry. **Review and Apply…** and
**Remove All Changes…** are dimmed while no change waits, and on a page that does
not show the queued changes. **Go** marks the
open page, **View** whether the sidebar shows the page names and whether
the **Console** is open. Entries show their shortcut. **Report Bug…** opens
the issue tracker of Garuda Toolbox in your browser.

The global menu belongs to the window. The command line has no
counterpart.

## See also

- [The Console](console.md)
- [Maintenance](maintenance.md)
- [App Catalog](discover.md)
- [Settings and About](settings.md)
