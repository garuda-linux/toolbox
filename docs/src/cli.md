# The command line

`garuda-toolbox` without a command opens the window. With a command it answers
in the terminal:

```console
$ garuda-toolbox
$ garuda-toolbox --page maintenance
$ garuda-toolbox status
$ garuda-toolbox update --yes
```

> [!TIP]
> For all options and limits of a command, add `--help` or open its man page,
> such as `man garuda-toolbox-services-list`.

The package installs completion for
[bash](https://wiki.archlinux.org/title/Bash),
[fish](https://wiki.archlinux.org/title/Fish) and
[zsh](https://wiki.archlinux.org/title/Zsh). `Tab` completes commands, options
and the names your system has, such as services and kernels.

## Opening the window

| Option              | What it does                                                          |
| ------------------- | --------------------------------------------------------------------- |
| `--page <page>`     | Opens a page. `garuda-toolbox pages` lists the ids.                   |
| `--action <action>` | Runs an action of that page, as in `--page diagnostics --action inxi` |
| `--setup-assistant` | Opens the Setup Assistant.                                            |
| `--boot-repair`     | Shows Boot Repair on an installed system too, for testing.            |

If the window is open already, it switches to the page. No second window opens.
Without a display, for example over SSH, the command ends with
`error: no display to open the window on, WAYLAND_DISPLAY and DISPLAY are not set`.

## Reading

These commands change nothing:

| Command                    | What it prints                                                    |
| -------------------------- | ----------------------------------------------------------------- |
| `status`                   | What Home shows: updates, files to merge, health, restart, facts. |
| `doctor`                   | What the toolbox needs, whether it works, and the fix.            |
| `pages`                    | The page ids for `--page`.                                        |
| `guide list`, `guide show` | The [user guide](guide.md) as text.                               |
| `services list`, `show`    | The services, yours with `--user`.                                |
| `toggle list`, `show`      | The switches and whether each is on.                              |
| `apps list`                | The apps of the App Catalog.                                      |
| `packages search`, `show`  | Repository and installed packages, the AUR's with `--aur`.        |
| `kernels list`             | Installed and available kernels.                                  |
| `dkms list`                | The DKMS modules and those missing for a kernel.                  |
| `locales list`             | The locales, the enabled ones marked.                             |
| `users list`               | The people's accounts, every account with `--all`.                |
| `groups list`              | The groups with their members.                                    |
| `boot show`, `entries`     | The boot settings and the entries of the boot menu.               |
| `configs list`, `show`     | The configuration files.                                          |
| `merges list`, `show`      | The `.pacnew` and `.pacsave` files to merge.                      |
| `network show`             | The connection, the radios and the network services.              |
| `tweaks list`              | The settings of System Tweaks.                                    |
| `settings list`, `get`     | The settings of the app.                                          |

Every `list` takes `--search <text>`. Some take filters, such as
`services list --failed` or `apps list --installed`.

`status --brief` prints one line for a login message or a status bar, such as
`2 updates, 1 warning, disk space low`. `status --watch` stays open and prints
again when something changed.

On a terminal, long output opens in a pager. To print it directly, add
`--no-pager`.

## Diagnostics

```console
$ garuda-toolbox diagnostics inxi
$ garuda-toolbox diagnostics all --upload
```

The report is `inxi`, `garuda-health`, `systemd-analyze`, `journalctl`,
`pacman`, `dmesg` or `all`. `--upload` asks first, replaces [personal
data](diagnostics.md#what-the-upload-replaces) and puts the report on
`bin.garudalinux.org` as an encrypted paste. Whoever has the link can read it.
The command prints a link to delete the paste as well.

## Changing the system

A command that changes the system shows its plan and asks before it runs:

```text
◆ Plan · 2 steps
├─ Refresh the keyring
│  pacman-key --refresh-keys
└─ Restart services
   systemctl restart -- sshd.service
   systemctl show --property=Id,ActiveState,Type -- sshd.service

◇ Run 2 steps? [y/N] y

✓ Refresh the keyring                                12.0s
✓ Restart services                                    0.3s

◆ Done · 2 steps in 12.6s
```

When the helper runs in test mode, the last line is
`◆ Test mode, nothing was changed · 2 steps in 0.1s` instead.

| Option        | What it does                                                    |
| ------------- | --------------------------------------------------------------- |
| `--dry-run`   | Prints the plan and changes nothing.                            |
| `-y`, `--yes` | Runs without the question. Needed in scripts, without terminal. |

Your password is asked in the dialog of your desktop. Without one, for example
over SSH, it is asked in the terminal.

A change that can lose data or end your session wants its name typed instead of
`y`. `--yes` skips that question too.

> [!WARNING]
> With `--yes` nothing asks before a removal. Look at the plan
> with `--dry-run` first.

`Ctrl+c` lets the running step end and skips the rest. A second `Ctrl+c` stops
the step at once. If that step was installing packages, install them again, as a
warning says.

> [!NOTE]
> Only one change runs at a time. While the window or another command applies
> changes, the next command waits for it.

### Update

```console
$ garuda-toolbox update
$ garuda-toolbox update --aur
```

`--aur` also updates the AUR packages. You review their build files first, so it
needs a terminal and `--yes` does not skip the review.

### The queue

`queue add` puts a change on the list the window shows under its changes,
instead of running it at once:

```console
$ garuda-toolbox queue add packages install gimp
$ garuda-toolbox queue add services enable sshd.service
$ garuda-toolbox queue add kernels default linux-lts
$ garuda-toolbox queue show
$ garuda-toolbox queue remove gimp
$ garuda-toolbox queue apply
```

`queue remove` takes the name or the number `queue show` prints. `queue clear`
empties the queue. Adding the opposite of a queued change takes that change
back.

A change that can no longer run is left out. Each queue command but
`queue clear` names it and the reason in a warning. It has no number and stays
in the queue until you take it back by its name with `queue remove`, or until
the next `queue apply`, which removes it even when you then answer no. A run
with `--dry-run` keeps it.

If the queue masks or disables services that your session needs, `queue apply`
asks for their names, separated by a space. A plain `y` runs nothing.

`queue show` marks a change whose run was cut off, for example by a power loss.
`queue apply` runs all its steps again. See
[Review and apply changes](applying.md).

### Services

```console
$ garuda-toolbox services restart sshd.service
$ garuda-toolbox services enable bluetooth
$ garuda-toolbox services mask cups.service
```

| Command             | What it does                                           |
| ------------------- | ------------------------------------------------------ |
| `start`, `stop`     | Starts or stops the service now.                       |
| `restart`, `reload` | Restarts it, or reloads its configuration.             |
| `enable`            | Starts it now and at every boot.                       |
| `disable`           | Stops it now and no longer starts it at boot.          |
| `mask`, `unmask`    | Keeps anything from starting it, or allows that again. |

`--user` changes one of your own services instead of the system's. A masked
service has to be unmasked before it can be started or enabled. See
[Services](services.md).

### Switches and apps

```console
$ garuda-toolbox toggle on pipewire-support
$ garuda-toolbox apps install firefox
$ garuda-toolbox apps remove firefox
```

`toggle` works for the switches of Components, System Tweaks, Gaming and the
Setup Assistant. As on the page, a switch brings what it needs and turns off
what conflicts with it. `toggle list` and `apps list` print the ids.

### Packages

```console
$ garuda-toolbox packages search editor
$ garuda-toolbox packages install gimp
$ garuda-toolbox packages install --aur paru-bin
$ garuda-toolbox packages remove gimp inkscape
```

`remove` also removes the dependencies nothing else needs. `install --aur` shows
the build files of each package and asks before it builds, also with `--yes`.
See [Install from the AUR on the command
line](packages.md#install-from-the-aur-on-the-command-line).

### Kernels and DKMS

```console
$ garuda-toolbox kernels install linux-lts
$ garuda-toolbox kernels headers linux-lts
$ garuda-toolbox kernels default linux-lts
$ garuda-toolbox kernels remove linux-zen
$ garuda-toolbox dkms build --kernel linux-lts
```

A new kernel is used after the next restart. The running kernel cannot be
removed. DKMS needs the headers of a kernel to build modules for it, and
`dkms build` builds those that are missing. See [Kernels](kernels.md).

### Maintenance

```console
$ garuda-toolbox maintenance list
$ garuda-toolbox maintenance run clean-package-cache
$ garuda-toolbox maintenance reset list
$ garuda-toolbox maintenance reset fish
```

`run` takes the id of a task or repair, which `maintenance list` prints. `reset`
puts Garuda's defaults over your settings of an app and keeps each replaced file
as a backup beside it. See [Maintenance](maintenance.md).

### Users and groups

```console
$ garuda-toolbox users add grace --full-name "Grace Hopper" --admin
$ garuda-toolbox users edit ada --shell /usr/bin/fish --add-group docker
$ garuda-toolbox users password ada
$ garuda-toolbox users lock guest
$ garuda-toolbox users remove guest
$ garuda-toolbox groups add media
```

The password is asked on the terminal, or read from standard input with
`--password-stdin`. It is never an argument, as other users could see it.
`remove` keeps the home folder unless you add `--delete-home`. You cannot lock
or remove your own account. See [Users](users.md).

### Languages

```console
$ garuda-toolbox locales enable de_DE.UTF-8
$ garuda-toolbox locales system de_DE.UTF-8
$ garuda-toolbox locales packs install firefox-i18n-de
```

`system` sets the language of the system, which has to be enabled first. `packs`
lists, installs and removes the translations of installed programs. See
[Languages](locales.md).

### Boot options

```console
$ garuda-toolbox boot entries
$ garuda-toolbox boot set default gnulinux-simple-1
$ garuda-toolbox boot set timeout 3
$ garuda-toolbox boot set quiet off
$ garuda-toolbox boot param add nowatchdog
$ garuda-toolbox boot param remove nowatchdog
```

| Setting                                                       | Value                                  |
| ------------------------------------------------------------- | -------------------------------------- |
| `default`                                                     | An id of `boot entries`                |
| `timeout`                                                     | Seconds. On GRUB, `-1` waits for a key |
| `remember`, `quiet`, `splash`, `mitigations-off`, `sysrq`     | `on` or `off`                          |
| `plymouth`                                                    | An installed theme                     |
| `submenus`, `os-prober` (GRUB only)                           | `on` or `off`                          |
| `background`, `theme` (GRUB only)                             | A full path or `none`                  |
| `editor`, `auto-entries`, `auto-firmware` (systemd-boot only) | `on`, `off` or `none`                  |

While `remember` is on, the last entry boots again, and `boot set default` and
`kernels default` are refused. `boot set remember off` lifts that. See
[Boot Options](boot-options.md).

### Configuration files

```console
$ garuda-toolbox configs edit pacman-config
$ garuda-toolbox merges show /etc/pacman.conf.pacnew
$ garuda-toolbox merges resolve /etc/pacman.conf.pacnew --take-new
$ garuda-toolbox merges resolve /etc/locale.gen.pacsave --keep
```

`configs edit` opens the file in `$VISUAL` or `$EDITOR`, shows your changes and
asks before it saves them. Only editors that run in the terminal work, such as
micro, nano, vim or helix. See [Config files](config-files.md).

`merges resolve --keep` keeps the file in use and removes the copy. `--take-new`
puts the copy in its place and keeps the old file in
`/var/lib/garuda-toolbox/backups`. To pick single changes, use the window, see
[Home](home.md).

### Network

```console
$ garuda-toolbox network radio wifi off
$ garuda-toolbox network drivers list
$ garuda-toolbox network drivers blacklist r8169
$ garuda-toolbox network drivers unload r8169
$ garuda-toolbox network public-address
$ garuda-toolbox network ping garudalinux.org
```

`drivers load` and `unload` last until the next start. `blacklist` keeps a
driver from loading at every start, `allow` takes that back. `public-address`
asks geoip.kde.org. See [Network](network.md).

### System Tweaks

```console
$ garuda-toolbox tweaks dns cloudflare
$ garuda-toolbox tweaks wifi-backend iwd
$ garuda-toolbox tweaks hblock on
$ garuda-toolbox tweaks update-flag update-aur on
```

See [System Tweaks](system-settings.md).

### Boot Repair

```console
$ garuda-toolbox bootrepair show
$ garuda-toolbox bootrepair regenerate /dev/nvme0n1p2
$ garuda-toolbox bootrepair reinstall /dev/nvme0n1p2 --target /dev/nvme0n1p1
```

These work on the live ISO. `regenerate` builds the boot files of a system
again, `reinstall` installs its boot loader again. The passphrase of an
encrypted system is asked, or read from standard input with
`--passphrase-stdin`. See [Boot Repair](boot-repair.md).

### Setup Assistant and settings

```console
$ garuda-toolbox setup list
$ garuda-toolbox setup apply firefox strawberry-player
$ garuda-toolbox settings set update-check 30
$ garuda-toolbox settings set dark-scheme nord
```

`setup apply` installs several choices of the assistant in one plan. An open
window uses a changed setting after its next start. See [Settings](settings.md).

| Setting                                                                  | Value                                       |
| ------------------------------------------------------------------------ | ------------------------------------------- |
| `language`                                                               | A language such as `de-DE`, or `system`     |
| `update-check`                                                           | 5 to 1440 minutes, or `never`               |
| `log-level`                                                              | `error`, `warn`, `info`, `debug` or `trace` |
| `dark-scheme`, `light-scheme`                                            | A color scheme such as `nord`, or `system`  |
| `start-at-login`, `user-services`, `copy-reports`, `aur`, `blur-desktop` | `on` or `off`                               |

## Output options

| Option                        | What it does                                          |
| ----------------------------- | ----------------------------------------------------- |
| `--json`                      | Prints JSON, see [For scripts](#for-scripts).         |
| `--color auto\|always\|never` | Color. `auto` colors a terminal only.                 |
| `--width <columns>`           | Cuts long cells to this width.                        |
| `--no-pager`                  | Prints directly instead of in a pager.                |
| `-q`, `--quiet`               | Leaves out the spinner and the `hint:` lines.         |
| `-v`, `--verbose`             | Shows the words of the failed program under an error. |

## Environment variables

| Variable                        | What it does                                                                  |
| ------------------------------- | ----------------------------------------------------------------------------- |
| `GARUDA_TOOLBOX_PAGER`, `PAGER` | The pager, `less -FRX` without either. `cat` prints directly.                 |
| `NO_COLOR`, `CLICOLOR`          | Leave color out, `CLICOLOR` when it is `0`.                                   |
| `CLICOLOR_FORCE`, `FORCE_COLOR` | Color a pipe too, and win over the two above.                                 |
| `GARUDA_TOOLBOX_GLYPHS`         | The signs of plans and lists: `nerd`, `unicode` or `ascii`.                   |
| `VISUAL`, `EDITOR`              | The editor of `configs edit`.                                                 |
| `GARUDA_TOOLBOX_LOG`            | The log level, such as `debug`. The window then logs to the terminal as well. |

`man garuda-toolbox` lists the others.

## For scripts

The output is English in every language of the system. Read `--json` rather than
the text, and tell errors apart by their [exit code](#exit-codes).

Every object has `"schema": 1`. A later version that renames a field raises the
number. A list holds its rows in `rows`:

```json
{
  "schema": 1,
  "rows": [
    {
      "id": "sshd.service",
      "active": "active",
      "sub_state": "running",
      "at_boot": true,
      "description": "OpenSSH Daemon"
    }
  ]
}
```

`id` is the name the commands take, `name` the one people read. A field without
a value is `null`. A fact of `status --json` has a `state`: `ok` with its
`value`, `unavailable` when the system does not have it, or `failed` with its
`cause`.

`diagnostics`, `configs show`, `merges show`, `network ping` and
`network traceroute` print the text of a file or program and refuse `--json`. So
do the commands that only change the app's own files, such as `queue add` and
`settings set`.

### Errors

An error is a line on standard error that starts with `error:`, with a `hint:`
line under it when something helps. With `--json` it is an object on standard
error instead:

```json
{
  "schema": 1,
  "error": {
    "message": "not available: the accounts could not be read",
    "code": 5,
    "reason": "unavailable"
  }
}
```

`hint` and `detail`, the program's own words, are there when they are known. A
note that does not stop the command is an object with `warning` in place of
`error`.

### JSON Lines

A change with `--json` needs `--yes` or `--dry-run`, as it cannot ask. It prints
one object per line on standard output:

```json
{"schema":1,"event":"plan","steps":[{"step":1,"command":["systemctl restart -- sshd.service"]}]}
{"schema":1,"event":"started","step":1,"of":1,"command":["systemctl restart -- sshd.service"]}
{"schema":1,"event":"finished","step":1,"outcome":"done","seconds":0.412}
{"schema":1,"event":"done","ok":true}
```

| `event`    | Fields                          | When                                                      |
| ---------- | ------------------------------- | --------------------------------------------------------- |
| `plan`     | `steps`, each `step`, `command` | Before the first step. Empty when there is nothing to do. |
| `started`  | `step`, `of`, `command`         | A step starts.                                            |
| `output`   | `step`, `line`                  | A line the program printed.                               |
| `finished` | `step`, `outcome`, `seconds`    | A step ended: `done`, `failed`, `cancelled` or `skipped`. |
| `warning`  | `message`                       | A note, at any time.                                      |
| `error`    | `message`, `hint`, `detail`     | Something went wrong.                                     |
| `done`     | `ok`                            | Last. `ok` is `true` when every step ended well.          |

A change that is refused before its plan prints only the error object on
standard error. A step that asks questions, such as the build of an AUR package,
cannot run with `--json`.

### Exit codes

The codes keep their meaning in later versions.

| Code | Reason        | Meaning                                                                                                                                                                                                                |
| ---- | ------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 0    | `success`     | Done, also when there was nothing to do, such as starting a running service or a switch already as asked. `status` and `doctor`: nothing needs attention.                                                              |
| 1    | `failure`     | A change or a read failed.                                                                                                                                                                                             |
| 2    | `usage`       | The arguments were wrong, such as a name that is not well formed.                                                                                                                                                      |
| 3    | `declined`    | You answered no.                                                                                                                                                                                                       |
| 4    | `needs-yes`   | No terminal to ask on: pass `--yes`. Or a step asks while it runs and there is no terminal.                                                                                                                            |
| 5    | `unavailable` | Not available on this system, such as a service, kernel or locale this system does not have, or a display for the window.                                                                                              |
| 6    | `denied`      | The password dialog or the helper turned it down.                                                                                                                                                                      |
| 8    | `page-rule`   | Refused by the page's rules, such as removing root or a password that does not match. The page refuses the same click.                                                                                                 |
| 9    | `attention`   | `status` found something that needs attention: updates, files to merge, a last update more than 14 days ago, health, a restart, low disk space, a failed service, a clean-up. `doctor` found a part missing or broken. |
| 129  | `hung-up`     | `SIGHUP` stopped it, such as a closed terminal. A change stops as with `Ctrl+c`.                                                                                                                                       |
| 130  | `interrupted` | `Ctrl+c` stopped it.                                                                                                                                                                                                   |
| 131  | `quit`        | `SIGQUIT` stopped it, such as `Ctrl+\`. A change stops as with `Ctrl+c`.                                                                                                                                               |
| 143  | `terminated`  | `SIGTERM` stopped it, such as `kill`. A change stops as with `Ctrl+c`.                                                                                                                                                 |

When `status` finds something that needs attention and also fails to read a
part, it ends with 9.

## See also

- [Review and apply changes](applying.md)
- [Console](console.md)
- [Troubleshooting](troubleshooting.md)
- In the ArchWiki: [pacman](https://wiki.archlinux.org/title/Pacman),
  [systemd](https://wiki.archlinux.org/title/Systemd#Using_units)
