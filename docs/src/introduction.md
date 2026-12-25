# Introduction

Garuda Toolbox updates, cleans up, configures and repairs Garuda Linux and other
Arch based systems from one window.

The app runs with your own account. If a change needs administrator rights, your
desktop asks for your password.

![The Home page with the greeting, the System status section and cards that open the pages](images/home.png)

## Start the app

Open **Garuda Toolbox** from the application menu, or run `garuda-toolbox` in a
terminal. If the app is already open, its window is brought back instead of
opening a second one.

> [!TIP]
> To open a page directly, add its name, for example
> `garuda-toolbox --page maintenance`. `garuda-toolbox pages` lists the names.

## Find your way

The sidebar on the left lists the pages in three groups, with **Home** above
them:

| Group       | What you do there           | Pages                                                                                                                                                                                                                               |
| ----------- | --------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| **Install** | Add apps and features       | [Setup Assistant](setup-assistant.md), [Components](components.md), [Gaming](gaming.md), [App Catalog](discover.md), [Packages](packages.md)                                                                                        |
| **System**  | Change how the system works | [Services](services.md), [System Tweaks](system-settings.md), [Kernels](kernels.md), [Languages](locales.md), [Users and Groups](users.md), [Config Files](config-files.md), [Network](network.md), [Boot Options](boot-options.md) |
| **Care**    | Update, clean up and repair | [Maintenance](maintenance.md), [Boot Repair](boot-repair.md), [Diagnostics](diagnostics.md)                                                                                                                                         |

**Boot Repair** only shows on the Garuda live system.

- **Search** at the top of the sidebar opens the [command
  palette](command-palette.md), which finds pages, apps and packages.
- The button beside it collapses the sidebar to its icons.
- `F1` opens this guide at the page you are on.

## Change something

Most changes do not happen right away. They wait in a queue until you apply
them:

1. Make your changes, on as many pages as you want.
2. Click **Review** at the bottom of the window to see what will happen.
3. Click **Apply** and enter your password.

The [Console](console.md) opens and shows the progress. See [Review and apply
changes](applying.md) for details.

> [!NOTE]
> Buttons with **Now** in their name, such as **Run Now**, do not wait in the
> queue. They start at once.

## If a page cannot read the system

If a part of the system cannot be read, the page shows a message at the top. Fix
the cause and click **Read Again**. See [Something could not be
read](troubleshooting.md#something-could-not-be-read).

If a page says **not available on this system**, the system does not have what
the page works with, for example GRUB. This is not an error.

## See also

- [Review and apply changes](applying.md)
- [Home and system status](home.md)
- [Troubleshooting](troubleshooting.md)
- [The command line](cli.md)
