# Settings and About

![The Settings page with its Appearance, Behavior and Diagnostics sections](images/settings.png)

## Settings

Open **Settings** at the bottom of the sidebar. Every change takes effect at
once.

| Setting                                       | What it does                                                            |
| --------------------------------------------- | ----------------------------------------------------------------------- |
| **Language**                                  | The language of the app                                                 |
| **Theme**                                     | Dark, light or the same as your desktop                                 |
| **Dark color scheme**, **Light color scheme** | The colours of the app, see [Pick a color scheme](#pick-a-color-scheme) |
| **Reduced motion**                            | Turns off animations                                                    |
| **Start at login**                            | Opens the app each time you log in                                      |
| **Check for updates automatically**           | Looks for updates in the background                                     |
| **Services page opens on**                    | Shows the services of the system or of your account first               |
| **Show AUR packages**                         | Adds packages from the [AUR](packages.md#packages-from-the-aur)         |
| **Blur the desktop behind the window**        | Makes the window translucent, if your desktop supports it               |
| **Copy reports to the clipboard**             | Copies every finished [report](diagnostics.md)                          |
| **Log file detail**                           | How much the app writes to its log                                      |

### Change the language

Choose a language under **Language**. **System language** uses the language of
your desktop. Text that is not translated yet shows in English.

> [!NOTE]
> This only changes the app. To change the language of the whole system, see
> [Languages](locales.md).

### Pick a color scheme

By default, the app uses the colours of your desktop. To use another scheme,
such as Catppuccin or Nord, choose it under **Dark color scheme** or **Light
color scheme**. **Theme** decides which of the two is used. **System** goes back
to the colours of your desktop.

### Check for updates less or more often

Change the minutes under **Time between checks**. The default is 60. A shorter
time uses more data, since every check downloads the package lists.

If you turn off **Check for updates automatically**, updates are only checked
when the app starts, after an apply and when you click **Read Again** on
[Home](home.md).

### Prepare a bug report

1. Set **Log file detail** to **Detailed**.
2. Do again what caused the problem.
3. Open the [issue
   tracker](https://gitlab.com/garuda-linux/applications/toolbox/-/issues) and
   describe what happened. Attach the file
   `~/.local/state/garuda-toolbox/garuda-toolbox.log`.

> [!NOTE]
> The log can contain names of files and folders. Read it before you attach it.

## About

![The About page with its hero, its facts, the Help links and Garuda Linux on the web](images/about.png)

**About** shows the version of the app and links to the Garuda Linux wiki, the
forum, the other websites of Garuda Linux and its community.

**Copy System Details** copies the version of the app, your desktop and your
kernel. Paste them into a bug report. Your user name is not included.

## See also

- [Diagnostics](diagnostics.md)
- [Languages](locales.md)
- [The command line](cli.md)
