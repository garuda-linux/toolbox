# System Tweaks

**System Tweaks** changes how your system works: the login shell, the DNS
server, the Wi-Fi backend, ad blocking, and options for updates, performance and
your desktop.

![The System Tweaks page with its shell, DNS and toggle sections](images/system-settings.png)

A changed setting says **Changes with Apply**. It takes effect once you [apply
your changes](applying.md).

## Change your login shell

Choose a [shell](https://wiki.archlinux.org/title/Command-line_shell) under
**Login shell**. It is used from your next login.

> [!WARNING]
> Keep a shell such as [Bash](https://wiki.archlinux.org/title/Bash) or
> [Zsh](https://wiki.archlinux.org/title/Zsh) as login shell, since some
> programs expect one. To use [fish](https://wiki.archlinux.org/title/Fish), set
> it in the profile of your terminal instead.

## Choose a DNS server

The [DNS](https://wiki.archlinux.org/title/Domain_name_resolution) server
translates names such as `garudalinux.org` into addresses. Choose one under
**DNS server**:

| Choice                          | Who answers                                  |
| ------------------------------- | -------------------------------------------- |
| **From your network (default)** | Your router, usually your internet provider  |
| **Google (8.8.8.8)**            | Google                                       |
| **Cloudflare (1.1.1.1)**        | Cloudflare                                   |
| **Quad9 (9.9.9.9)**             | Quad9, which also blocks known harmful sites |

If names in your home or company network do not work any more, go back to the
default.

## Switch the Wi-Fi backend

If your Wi-Fi connects slowly or drops often, you can try
[iwd](https://wiki.archlinux.org/title/Iwd) instead of
[wpa_supplicant](https://wiki.archlinux.org/title/Wpa_supplicant). Choose it
under **Wi-Fi backend**.

> [!NOTE]
> The network is interrupted for a moment while the change is applied.

## Block ads

Turn on **Ad blocking** to block known advertising addresses for the whole
system. The list is kept up to date. To remove it, turn the switch off.

If a website does not work any more, turn off the switch to see whether the
block list is the reason.

## Set the options for updates

The **Garuda Update** switches change what happens when you update the system:

| Option                      | Effect                                                                                         |
| --------------------------- | ---------------------------------------------------------------------------------------------- |
| **Skip mirrorlist refresh** | Does not look for the fastest [mirrors](https://wiki.archlinux.org/title/Mirrors) first        |
| **Update AUR packages**     | Updates packages from the [AUR](https://wiki.archlinux.org/title/Arch_User_Repository) as well |
| **Non-interactive pacman**  | Does not ask questions during the update                                                       |
| **Skip disk space check**   | Does not check whether enough space is free                                                    |

> [!WARNING]
> Leave the disk space check on. An update that runs out of space can leave the
> system half updated.

## Tune performance and power

The sections **Common**, **Performance** and **Powersaving** work like
[Components](components.md): install a program or enable a service, then apply.
For example, `profile-sync-daemon` keeps the browser profile in memory, and
`power-profiles-daemon` adds the power profiles of your desktop.

If a row says **Needs …**, install that program first. See [Improving
performance](https://wiki.archlinux.org/title/Improving_performance) and [Power
management](https://wiki.archlinux.org/title/Power_management) in the ArchWiki
for the background.

## Change desktop and app settings

These settings are in the section **Desktop and Apps**. They only change your
own account.

| Setting                         | Effect                                                                                                      |
| ------------------------------- | ----------------------------------------------------------------------------------------------------------- |
| **Audio no-suspend**            | Keeps sound devices awake. This helps if you hear a pop or click when a sound starts.                       |
| **KDE borderless maximize**     | Hides the title bar of maximized windows. Only on KDE Plasma.                                               |
| **Disable Discord auto-update** | Stops Discord from asking for an update that your system has not installed yet. Restart Discord afterwards. |

> [!NOTE]
> Sound stops for a moment while **Audio no-suspend** is applied.

## If a setting says State not known

The app could not read this setting, so it cannot be changed. Click **Read
Again** at the top. If this does not help, see [Something could not be
read](troubleshooting.md#something-could-not-be-read).

## See also

- [Components](components.md)
- [Network](network.md)
- [Services](services.md)
- [Review and apply changes](applying.md)
