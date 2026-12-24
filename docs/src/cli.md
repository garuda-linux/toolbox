# The command line

`garuda-toolbox` is also a command line tool. Without a command it opens the
window. With one it answers in the terminal and never opens a window.

The following commands open the window, open the window on a page, print
what needs attention and update the system without asking:

```console
$ garuda-toolbox
$ garuda-toolbox --page maintenance
$ garuda-toolbox status
$ garuda-toolbox update --yes
```

Every command explains itself with `--help`, and a group without one of its
commands, such as `garuda-toolbox services`, prints its help the same way,
on standard output with exit code 0. `man garuda-toolbox` shows
the whole reference. Each command has a page of its own too, such as
`man garuda-toolbox-services-list`. Your shell completes commands, options
and the names of the system once the package is installed (bash, fish and
zsh): services (yours with `--user`), switches, apps, kernels, locales,
users, groups, configuration files, maintenance tasks, boot entries, network
drivers and pages. `packages install` completes the packages the
repositories offer, `packages remove` and `packages show` the installed
ones. With `--aur`, `packages install` and `packages show` complete the
AUR's packages from the copy of its package list that `packages search
--aur` keeps. A `Tab` neither downloads nor refreshes that copy: without
one it offers no AUR names until `packages search --aur` or the window
fetched it.
Language packs, guide pages, the Setup Assistant's choices and the kernel
parameters of `boot param remove` complete as well, and so do `system` and
the app's languages for `settings set language`. `kernels remove`,
`kernels headers`, `kernels default` and `dkms build --kernel` complete
only the installed kernels, `locales disable` and `locales system` the enabled locales and
`apps remove` the installed apps. `boot set plymouth` completes the
installed themes, `boot set background` and `theme` `none` and the files
below a full path, and `settings set update-check` `never`. `help` completes
the command names, `queue add` only the commands and options the queue takes and then
the change as the command itself does, and
`diagnostics` and `--page diagnostics --action` the reports. Services
complete by the name as people read it, `services enable`, `disable`, `start`
and `restart` leave the masked ones out and `services unmask` offers only those. Bash gets each name with a
backslash before a space, `>` or a bracket. Only root may read `/boot/grub/grub.cfg` on
Garuda, so `boot set default` completes the entries the last read of the
boot menu kept: `boot entries`, `boot set default`, `kernels list` or the
Boot page, run as you, keep them in
`$XDG_CACHE_HOME/garuda-toolbox/boot-entries`. The queue commands take the
titles of the entries from there too.
Completion never asks for a password and offers nothing for a part it
cannot read. Without the package, load it by hand:
`source <(COMPLETE=bash garuda-toolbox)` in bash,
`COMPLETE=fish garuda-toolbox | source` in fish, or
`source <(COMPLETE=zsh garuda-toolbox)` in zsh.

A name the system does not have ends with a hint when a close one exists:
``hint: did you mean `sshd.service`?``

## Opening the window

| Option              | What it does                                                           |
| ------------------- | ---------------------------------------------------------------------- |
| `--page <page>`     | Opens the window on a page. `garuda-toolbox pages` lists the page ids. |
| `--action <action>` | Runs an action of that page once it is open, see below.                |
| `--setup-assistant` | Opens the window on the Setup Assistant.                               |
| `--boot-repair`     | Shows Boot Repair on an installed system too, for testing it.          |

If the window is open already, the running window opens the page and asks to
come to the front ([Introduction](introduction.md) says when it does). No
second window opens.

Boot Repair is a page of the live ISO. On an installed system `--page
boot-repair` ends with exit code 5 and a hint, unless `--boot-repair` stands
beside it. With `--boot-repair` a running window opens Boot Repair. One that
was started without it cannot show the page and says so in a notification.

The window writes only warnings and errors of its log to standard error,
the whole log goes to the log file. Without a display, for example over
SSH, it ends with exit code 5 and
`error: no display to open the window on, WAYLAND_DISPLAY and DISPLAY are not set`.

The diagnostics page takes a report as its action:

```console
$ garuda-toolbox --page diagnostics --action inxi
```

## Reading

These commands only read. Each takes `--json` for scripts. The other
`list`, `show` and `entries` commands of the sections below read
too and take `--json` as well, but for `configs show`, which prints the file
itself, and `merges show`, which prints a diff. Both refuse `--json` with exit
code 2.

| Command                                                           | What it prints                                                                                          |
| ----------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------- |
| `status`                                                          | What Home shows: updates, files to merge, health, restart and facts.                                    |
| `doctor`                                                          | What the toolbox needs, whether each part works, and the fix.                                           |
| `pages`                                                           | The page ids for `--page`, with their names.                                                            |
| `guide list`                                                      | The pages of the [user guide](guide.md), in the order of its parts.                                     |
| `guide show <page>`                                               | One page of the user guide as text, for example `guide show kernels`.                                   |
| `services list [--user]`                                          | The system's services, or your own with `--user`.                                                       |
| `services show <unit> [--user]`                                   | One service: its description, state and whether it starts at boot, with `--user` at login, or `masked`. |
| `toggle list [--page components\|system-settings\|gaming\|setup]` | The switches and whether each is on.                                                                    |
| `toggle show <id>`                                                | One switch: its page, state, what tells it is on and what it brings.                                    |
| `apps list [--category <category>]`                               | The App Catalog's apps and whether each is installed.                                                   |
| `packages search [<text>] [--installed\|--orphans\|--optional]`   | Repository and installed packages whose name or description matches.                                    |
| `packages show <package>`                                         | One package: repository, version, size, dependencies, files.                                            |
| `kernels list`                                                    | Installed and available kernels, the running and default ones marked.                                   |
| `locales list`                                                    | The locales, the enabled ones and the system's marked.                                                  |
| `users list [--all]`                                              | Root and the people accounts by user ID, every account with `--all`.                                    |
| `groups list`                                                     | The groups with their members, by group ID.                                                             |

A switch shows `on`, `off`, or `unknown` when its state could not be read.
`toggle show --json` holds its row of `toggle list --json` with
`description`, `checks` and `brings`, named as in the text.
`doctor` ends with exit code 9 when a part the toolbox needs is missing
or broken (see [Exit codes](#exit-codes)). Its `catalogs` line names every
catalog file that cannot be used, with the reason of the first.
Some groups run a read when no command follows them: `tweaks`,
`settings` and `guide` are their `list`, `network`, `boot` and `queue`
their `show`. The read's options go on the group too, so `tweaks --json`
is `tweaks list --json`. They never go before another command of the
group: `tweaks --json dns cloudflare` is refused.
Old names still work: `dkms status`, `network status` and `bootrepair
status` are the same as `dkms list`, `network show` and `bootrepair show`.
Some commands have a second name: `packages list` is `packages search`,
`network drivers block` is `network drivers blacklist`,
`network drivers unblock` is `network drivers allow`, `kernels
set-default` is `kernels default`, `locales set-system` is `locales
system`, and `apps uninstall`, `kernels uninstall` and `packages
uninstall` are the `remove` commands.

Every `list` takes `--search <text>`, which keeps the rows whose name or shown
name holds the text, upper or lower case alike. `configs list` also searches
the path of each file. Some lists take filters of their
own: `services list --running`, `--failed`, `--enabled`, `--disabled`,
`--masked` or `--dead`, `toggle list --on` or `--off`, `apps list --installed`,
`kernels list --installed` and `locales list --enabled`. Filters apply to
`--json` too. The title still counts the whole list and says how many are shown.
`users list` without `--all` says how many system accounts are hidden instead.

On a terminal, lists and `show` commands open in a pager:
`$GARUDA_TOOLBOX_PAGER`, else `$PAGER`, else `less -FRX`, which quits at
once when everything fits on the screen. `--no-pager`, or `cat` or an
empty value in the variable, prints directly. The value is split into
words and no shell reads it. The pager gets `LESS=FRX` and `LV=-c` when
these are unset, as git does, so `PAGER=less` keeps the colours too. Long
cells are cut to the terminal's width and end in `…`, but a name is never
cut. In a pipe nothing pages and nothing is cut.

Slow reads (`status`, `services list`, `kernels list`, `locales list`,
`dkms list`, `network show`) show a spinner on standard error while they
run, never with `--json` and never on a `TERM=dumb` terminal, so standard
output holds the result alone.

`status --brief` prints one line for a login message or a status bar,
such as `2 updates, 1 warning, disk space low` or `all good`. Parts that
could not be read are left out. A last update more than 14 days ago needs
attention as on Home, and the line names it, such as `last update 16 days
ago`. `--brief` does not go with `--json`, whose object holds every
fact: the two together end with exit code 2. `status` ends with exit code 9 when something needs attention, else
with 1 when a part could not be read (see [Exit codes](#exit-codes)).
`checkupdates` keeps one copy of the package databases per user, so an
update check waits while another one of the same user runs, in a second
`status` or in the window.

Besides the update check, `status` names the installed packages (with
the foreign ones), the running kernel, the uptime, the free space on
`/`, failed system services, orphans and how much a clean-up of the package cache frees.
In `--json` they are `packages`, `kernel`, `uptime_hours`, `disk`,
`failed_services`, `orphans` and `package_cache_bytes`. A clock behind the
boot time leaves the uptime `unknown`, `null` in `--json`. `--brief` adds
`disk space low`, `1 failed service` and `clean-up due` as Home does.

`Restart` and `Health` can disagree: `Restart` says `not needed` while a finding
below it says `A reboot is pending`. `Restart` counts only a full system update
that finished after the computer started. The finding comes from
`garuda-health`, which counts any package change since then.

`status --watch` reads the facts again every minute and prints what it shows only
when they changed, each time under the time they were read, such as
`14:02`. `--interval` sets the wait, such as `30s`, `5m` or `1h30m`, at
least one second and at most 24 hours. It goes with `--brief` (one line
per change, behind the time) or `--json` (one JSON object per line and
change, the shape `status --json` has). `Ctrl+c`, `Ctrl+\`, `SIGTERM` and `SIGHUP`
end it with exit code 0, the normal way to stop a watch.

## Diagnostics

For example:

```console
$ garuda-toolbox diagnostics inxi
$ garuda-toolbox diagnostics all --upload
```

The report is one of `inxi`, `garuda-health`, `systemd-analyze`,
`journalctl`, `pacman`, `dmesg` or `all`, the same as on the
[Diagnostics](diagnostics.md) page. It is printed in full, as text only:
`--json` is refused as a wrong argument with exit code 2.
Without a report the command prints an `error:` line with the reason, such as the
path of a pacman log that cannot be read.

With `--upload` it goes to `bin.garudalinux.org` as an encrypted paste
after a question, and the link and the delete link are printed. Whoever has
the link can read the report. The uploaded text has your user name, host
name, home folder, serials, UUIDs, hardware and public addresses replaced
([list](diagnostics.md#what-the-upload-replaces)), and the command says how
many before it asks. The printed report keeps them. `Ctrl+c` during the upload
ends the command, but the report may have reached the server by then.

## Changing the system

For example:

```console
$ garuda-toolbox update
$ garuda-toolbox update --yes
```

`update` updates the system now, through garuda-update where it is
installed. `--aur` also updates the outdated AUR packages after it. Their
build files are shown first, as for `install --aur`, and the review asks
before the system update starts. `--yes` does not skip the review, and
`--json` refuses such a plan, so `update --aur` needs a terminal and cannot
run in a script. `update --yes` without `--aur` can. The packages keep
their install reason.
When the helper cannot use the build folder, or paru gives no build order,
paru updates them instead, running as you.

Before anything changes, the command shows the plan, each step with what
it does and its commands dimmed under it, a command wider than the terminal
cut with `…`, and asks `Run 3 steps? [y/N]`,
or `Run it? [y/N]` for a single step. Only `y` or `yes` goes on. Then the
password dialog asks for your password, as in the window, and each step
shows as it starts, its program's output behind a line on the left, and
how it ended with the time it took. A line of the program wider than the
terminal ends in `…` instead of wrapping. A closing line tells how it went:

```text
◆ Plan · 2 steps
├─ Refresh the keyring
│  pacman-key --refresh-keys
└─ Restart services
   systemctl restart -- sshd.service
   systemctl show --property=Id,ActiveState,Type -- sshd.service

◇ Run 2 steps? [y/N] y

● Refresh the keyring  1/2
│  ==> Updating trust database...
✓ Refresh the keyring                                12.0s
● Restart services  2/2
✓ Restart services                                    0.3s

◆ Done · 2 steps in 12.6s
```

A failed step ends with `✗ … failed`, its last lines stay above it, and
the run ends with `◆ Not finished · 1 of 2 steps`. Standard error then
names the step and its exit code on an `error:` line, with a `hint:` line
under it. When standard output goes to a pipe or a file, the step's last
lines follow the `error:` line in place of the hint, so the terminal still
shows why. A refused password or a helper that stopped says why and what
helps. Every `error:` and `hint:` line comes after the closing line.
Questions of the
programs, such as paru's, are answered by typing.

Each step of several starts with its place in the plan, such as `2/5`,
and its last line says how long it took. The closing line says how long the whole
command worked, the work before the plan included, such as ranking the
mirrors, but not the wait for your answer. `--dry-run` on any command that changes
the system prints the plan and ends with 0, without asking or changing
anything. It cannot go with `--yes`. `diagnostics --dry-run` collects the
report but does not upload it.

On a terminal, output is in colour and every row of a list starts with a
mark: ● on or running, ○ off or stopped, ? not read, ✗ failed. In a pipe
or file, and always with `NO_COLOR` set, the marks and colours are left
out and the state stays as a word. The output of a step's program loses
its colour and cursor codes there, without colour and under `--json`, and
a progress bar keeps only the last state of each line, also of the bars
pacman draws over several lines. Those lines come a few lines late, once
the program cannot draw them again, or when it waits at a question. A
question of the program without its line break shows once the program
waits. The plan and the run of a change keep their signs in a pipe or
file, so a log shows how each step ended. A terminal with a Nerd Font,
found through `fc-list` from fontconfig, gets the font's glyphs for them,
unless the session is over SSH or on the Linux console. Each step then
shows an icon for what it changes: packages, services, users, boot,
network, configuration files, update and repair, or diagnostics. Without a UTF-8
locale they are plain ASCII, and so are the marks of a list, the spinner and
the `…` of a cut cell. `GARUDA_TOOLBOX_GLYPHS=nerd`, `unicode` or
`ascii` picks the set, another value gets a warning. Each list has a title with its count,
and a `hint:` line names the command that acts on it. `--json` gives the
same data for scripts.

When a program fails, one `error:` line says what could not be done. Add
`-v` or `--verbose` after the command to see the program's own words
under it. The whole log goes to the log file only, so the terminal shows
only the command's own output.

In a terminal without a desktop polkit agent, for example over SSH or on a
plain console, the password is asked in the terminal: before the first
password, the command starts polkit's text agent `pkttyagent` for itself
and stops it when it ends. It does so also when standard input comes from a
file or `/dev/null`, as long as the command runs in the foreground of its
terminal. A command in the background, such as one started with `&`, starts
no agent: it runs on when no password is needed or a desktop agent asks, and
otherwise it says `warning: no polkit agent can ask for the password, asking
through sudo`, and sudo's question waits until you bring the command back with
`fg`. A desktop agent of the session still asks first.
After `Ctrl+z` at the password question, `fg` brings the question back. It is
not printed again, and what you type stays hidden.
On a busy system polkit can need a while to take the agent, so the command waits
up to 30 seconds for it. What you type before a change asks for the password is
dropped. When pkttyagent is missing, ends or takes longer, and no
desktop agent runs either, nothing changes: the command says `not carried out:
the password question could not be set up` with the reason and ends with exit
code 6.

When pkexec is missing or cannot run, the command says `warning: pkexec is not
available, asking through sudo` and sudo asks for your password in the
terminal instead. It never does that after you closed the dialog or typed
a wrong password. Three wrong passwords or `Ctrl+d` at sudo's question end the
command with exit code 6, as at the password dialog.

What you type reaches a program only while one of its steps runs. While
the password dialog asks, no step runs, so your password never reaches a
program. When a program itself asks for a password, the answer is typed
without echo. `sudo` asks in English there, whatever your language. Typed
answers are read from a terminal only, never from a
pipe.

- `--yes` (or `-y`) skips the question.
- Without a terminal, for example in a script or a pipe, a change needs
  `--yes`. Without it nothing changes and the exit code is 4.
- A change with a risk the page asks about wants its name typed instead
  of `y`. The question names the risk, as the page does, for example
  `This cannot be undone.` before a removal. `--yes` covers that too. A
  dry run prints the risk as a warning. `queue add` asks for the name too,
  and only a terminal can answer it.
- With `--yes`, `update` runs garuda-update with its `--noconfirm`, so a
  script is not asked before the packages are installed. The repairs of
  `maintenance run remote-*` get `PACMAN_NOCONFIRM=1` for the same reason,
  as `remote-keyring` and others upgrade the system. Without `--yes`
  pacman's question waits in the terminal.
- A step that asks while it runs needs a terminal: the review of an AUR
  build, paru for `update --aur` when paru updates the AUR packages, and the
  repairs of garuda-update that ask "Are you sure?" themselves (all but
  `keyring`). Without a terminal nothing changes and the exit code is 4.

`Ctrl+c` while a change runs lets the running step end and skips the
rest. Standard error says `warning: stopping after this step, press Ctrl+C
again to stop it now`. A second `Ctrl+c` stops the running step at once.
Its cleanup still runs, such as an unmount. The review of an AUR build
stops at the first `Ctrl+c` and says `warning: stopping now, this step
cannot finish first`. A step that asks for a password itself stops at
the first `Ctrl+c` too. While no step runs, such as at the password question,
the first `Ctrl+c` or other signal closes the question, and no step starts
afterwards. The terminal shows again what you type. Either way the command waits
for the helper, marks the running step `⊘ … cancelled` and the steps that
did not run `○ … not run`, ends with
`◆ Cancelled · 0 of 2 steps` and exit code 130. After `queue apply`, what did not run stays
in the queue. Under `--json` the note is a `warning` line. When the signal
comes during the last step and that step still ends well, nothing was left to
stop: the command ends with `◆ Done` and exit code 0.

When the stopped step installs packages, a `warning:` line names them, as
`pacman` can list a package as installed although its install script was cut
off. Install them again with `sudo pacman -S` or, from the AUR, `paru -S`.

While `queue apply` runs, a window that opens does not load the queue, and
its Apply waits until the run is done. A command that edits the queue
meanwhile, such as `queue add` or a second `queue apply`, waits too and
prints `waiting for the queue, a queue apply runs` on standard error, under
`--json` as a `warning` line. `Ctrl+c` or `Ctrl+\` ends that wait, and the
queue stays as it is. Once the run ends, the window loads what is left in
the queue by itself, together with the changes you queued in the window
meanwhile. See
[The queued changes are not shown](troubleshooting.md#the-queued-changes-are-not-shown).

Only one run changes the system at a time. A direct change, such as
`packages install` or `services restart`, waits before it asks while the
window applies changes or another command runs, and prints `waiting for
other changes, in the window or another terminal` on standard error, under
`--json` as a `warning` line. A signal, such as `Ctrl+c` or `Ctrl+\`, ends
that wait before anything changed, with its own exit code. When `run.lock` in the
state folder cannot be locked, a warning says so and the command goes on.
The window does not wait: while a command runs, **Apply** and the buttons
that run at once say that other changes are still being applied.

`queue add` and `queue remove` do not wait for a run of the window. While the
window runs something in its Console, both end with `error: the window is
still running something, so its queue takes no change`. Run them again once it
is done.

A command that is killed leaves its running step to finish. The next change
waits for that step after you confirmed it and entered your password, with
the same words, and `Ctrl+c` ends the wait. The window says so in the
Console.

`queue add` with the opposite of a queued change takes that change back,
as a second click on the page does, and says `Took back Create the group
gtqa, 3 changes waiting.` A change the queue holds already says
`Nothing to do: the queue is like this already.` and exits with 0. A
change the system has already, such as a flag that is on, says `Nothing
to do: the system is like this already.` and exits with 0 too.

`queue remove` takes the number of a change in `queue show`, a name that list
prints for it, such as `firefox`, `fr_FR.UTF-8` or `mitigations=off`, or its
whole line in quotes, such as `"Install firefox"`. The kernel parameters are one
change, so one of them takes the whole change back. When a name fits several
changes, the command asks for the number.

`queue remove` takes back what came along with the change as well, as the
list in the window does, and names all of it: `Took back Install docker,
Install docker-compose, Start docker.socket at boot, 1 change waiting.` See
[See what waits](applying.md#see-what-waits).

`queue remove` keeps a queued removal that makes room for a queued AUR
build, as the list in the window does: it names the build and exits with 8.
Take the build back first. `queue add packages install` of that package is
refused the same way.

Under `Planned`, `queue show` lists the steps of the queue. A queued AUR
build has none there yet, so a line names it: `The build of sl-git from the
AUR comes on top. Its steps are known once the apply has read its build
order.` Under `--json` `steps` lacks them too, and `builds_without_steps`
holds the names of those builds, an empty array when there are none.
`queue apply` reads the order first and then shows every step.

`queue apply` on an empty queue says `Nothing to do: the queue is empty.`
A queue whose changes the system met meanwhile says `Nothing to do: the
system is as asked already.` Both exit with 0. `queue show` leaves out a
change the system met meanwhile, as the window's list does, and says so
in one line, such as `1 queued change is left out, the system is like
that already.`

`queue apply` checks a queue that an earlier run left, as the pages do.
For a queued lock, account removal or group change it reads the lock state
of the accounts through the helper. For a queued AUR build it reads the
package list of the AUR. When one of them cannot be read, nothing runs and
the exit code is 5. Before the plan, each queued AUR build gets a fresh
build order from paru, as the window does before every Apply. A build
without one stops the command the same way, and the message names the
package and the reason.
A queued AUR build that cannot run, as the AUR no longer has it or it
conflicts with an installed package, stays out of the run and in the queue.
A `warning: left out:` line names it with the reason. When nothing else is
queued, the reason is an `error:` line and the exit code is 8.
A queued change a page refuses by now, such as one for an account that is
gone or the removal of a protected package, stays out of the run too and
leaves the queue. `queue show` and `queue apply` name it with the reason, as
in `warning: left out: Lock the account ada. There is no user named ada.`
When nothing else is queued, `queue apply` ends with an `error:` line and
exit code 8.
A queued `users remove --delete-home` whose user is gone by then has
nothing left to do, and a warning names the home folder that stays.
Under `sudo` a queued AUR build stops it too, with exit code 5, because such
a build needs the window or a polkit agent. Apply it there.

A change of the locales or of the boot settings has a second step that puts it
into effect: `locale-gen`, `grub-mkconfig` or the rebuild of the boot images.
When a direct command stops or fails in that step, the file is changed already
and the same command would say `Nothing to do`. A `warning:` line then names the
step and the command to run as root. `queue apply` needs none, the change stays
in the queue and the next apply runs the step.

`SIGTERM` (as `kill` sends it), `SIGHUP` (a closed terminal) and `SIGQUIT`
(`Ctrl+\`) count as `Ctrl+c`. The first lets the running step end, a
second stops it. A stopped command ends with 143 for `SIGTERM`, 129 for
`SIGHUP` or 131 for `SIGQUIT`, which is 128 plus the number of the first
signal that came, as a shell reports it. The helper that carries out the
root steps counts `SIGTERM`, `SIGHUP` and `SIGQUIT` the same way when they reach it directly, as a closed terminal sends
them to it too. When the command line ends without a word, such as
through `kill -9`, the helper lets the running step end and starts no
further step. A stop that the command line did not ask for, such as a
`kill` of the helper alone, ends with `error: the helper ended before
the change was done` and exit code 1, as a helper that crashed does.
A signal at the password question ends the change the same way, with no `error:`
line. A signal while `queue apply` reads the queue and the system, at `Run it? [y/N]` or another
question, at a name to type, at a password or passphrase
question, or while the editor of `configs edit` is open ends the command with
the same codes before anything changes. The terminal's echo comes back and the
private copy of the edited file is removed.

### Services

For example:

```console
$ garuda-toolbox services restart sshd.service
$ garuda-toolbox services enable sshd.service --yes
$ garuda-toolbox services mask cups.service --user
```

| Command                   | What it does                                                                          |
| ------------------------- | ------------------------------------------------------------------------------------- |
| `services start <unit>`   | Starts the service now.                                                               |
| `services stop <unit>`    | Stops it now.                                                                         |
| `services restart <unit>` | Restarts it now.                                                                      |
| `services reload <unit>`  | Reloads its configuration now.                                                        |
| `services enable <unit>`  | Starts it now and at boot, or at login with `--user`, as the switch on the page does. |
| `services disable <unit>` | Stops it now and no longer starts it at boot or login.                                |
| `services mask <unit>`    | Masks it, so nothing can start it.                                                    |
| `services unmask <unit>`  | Unmasks it.                                                                           |

A unit without a type is a service, as for `systemctl`: `services start
bluetooth` starts `bluetooth.service`. An instance of a template unit, such
as `getty@tty3.service`, is taken whenever its template `getty@.service`
exists, also while systemd has not loaded the instance.

`services list` and `services show` take the description of a unit systemd
has not loaded from its unit file. Under `--json` the `description` is
`null` when neither names one. The text shows a name as people read it,
such as `app-garuda-system-maintenance@autostart.service` for systemd's
`app-garuda\x2dsystem\x2dmaintenance@autostart.service`. `--json` keeps
systemd's name in `id`. A name that would hold a space or another character
the commands refuse stays as systemd writes it. Quote it in a shell, since
it holds a `\`. The other `services` commands take either name.
When two units read alike and neither is named as typed, the command
lists systemd's names of both and ends with 5, so type one of those.

When a unit file changed since systemd read it, `services show` warns that
systemd still uses the older one and names the `systemctl daemon-reload` that
reads the new one. A restart before that starts the old command again.

`--user` changes one of your own services instead of the system's. As on
the Services page, starting a service that runs already or stopping one
that is not running changes nothing: the command says `Nothing to do: sshd.service runs already.`
and ends with 0, as a switch already as asked does.
`services reload` of a service that is not running, or that systemd says
cannot reload, is refused with exit 8, as the page greys **Reload** out.
`services start`, `restart`, `enable` and `disable` of a masked service
are refused with exit 8 too, as the page greys the switch out. Unmask it
first. A mask made at runtime, which `services show`
calls `masked at runtime`, is no work of `services mask`: `unmask` is refused
with exit 8 too and names the way to lift one made by hand.
`services enable` and `disable` of a static unit, whose unit file has no
`[Install]` section, or of a temporary one systemd made at runtime are
refused with exit 8 too, as the page greys their switch out.
When the unit file of an enabled service was deleted, systemd no longer lists
the service, but its link is left. `services disable` then exits with 8 and
prints the `rm` command that removes the link.
A second `Ctrl+c` during `start`, `stop`, `restart` or `reload` stops only
the wait for systemd: the step says `systemctl stopped waiting, systemd
may still carry out the job`, and the service may still change after the
command ended. `services show <unit>` tells where it stands.
`queue add` judges a service by the mask it has once the queue is applied,
as the page shows it: `enable` after a queued `unmask` is taken, after a
queued `mask` it is refused. `mask` after a queued `enable` is refused too:
take the enable back with `queue add services disable` first.
`services mask` of a service defined by a file of its own in
`/etc/systemd/system` (`~/.config/systemd/user` with `--user`) is refused
with exit 8, as systemd would refuse it.
Stopping, restarting, disabling or masking a service the session lives on (the login
screen, NetworkManager, polkit, the system bus, systemd-logind) wants its
name typed instead of `y`, or `--yes`, as the page asks first.

### Switches and apps

For example:

```console
$ garuda-toolbox toggle on pipewire-support
$ garuda-toolbox toggle off bluetooth-support --yes
$ garuda-toolbox apps install firefox
$ garuda-toolbox apps remove firefox
```

`toggle on <id>` and `toggle off <id>` work for every switch of
Components, System Tweaks, Gaming and the Setup Assistant. The id is the
one `toggle list` prints. A switch brings what it needs and turns off what
conflicts with it, as a click on the page does, and the page's rules
apply. When the other switch cannot go off, both stay on and a warning says
why. A switch that needs another one that is off is refused with exit
code 8, and the message names the switch to turn on first, such as
`ananicy-cpp` for `enable-ananicy-cpp`.
`apps install <id>` and `apps remove <id>` do the same for the App
Catalog, with the ids `apps list` prints. A switch, an app or a choice of
`setup apply` whose package no repository offers is refused with exit code 5,
as `packages install` refuses the package, and `toggle` takes no switch of
another desktop. A switch that is already as
asked plans no step, says `Nothing to do:` with the reason, such as that the
switch is on already, and ends with 0. Every command says it this way
when the system is as asked already.

### Packages

For example:

```console
$ garuda-toolbox packages search editor --json
$ garuda-toolbox packages show gimp
$ garuda-toolbox packages install gimp
$ garuda-toolbox packages remove gimp inkscape
```

`packages search` lists every repository and installed package whose name
or description holds the text, given alone or after `--search` as for every
`list`. `--installed` lists the installed ones only,
`--orphans` the dependencies nothing needs anymore and `--optional` the
dependencies that installed packages only list as optional. An installed
package the repository has a newer version of shows both, as `1.0-1 -> 1.0-2`.
In `--json`, `version` is the repository's and `installed.version` the
installed one. `--json` prints
an array, `packages show --json` one object, with sizes in bytes and the
install date in seconds since 1970. With `--aur` the dates
`first_submitted`, `last_modified` and `out_of_date` are seconds since
1970 too, and `null` where the AUR names none. `installed` is `null` or
an object with the installed `version` and `reason`, and `optional` holds
an `id` and a `reason` for each, as for a repository package.
`install` runs `pacman -S --needed`
for a package a repository offers. The name of a package group, such as
`ipa-fonts`, ends with exit code 5, and the message names the packages of
the group to choose from. A package that conflicts with an installed one,
or with another one the command or the queue installs, exits with 8 and
names the other one. In the queue, so does an install that needs a package
that waits for its removal, and that removal beside the install. `remove` runs `pacman -Rns`, which
takes the dependencies nothing else needs along. It refuses a group the same
way and names its installed packages. `packages show` refuses one too and
names all of its packages. `install` and `remove` take several packages. A
package that is already installed, or not installed for
`remove`, is left out with a warning, also by `install --aur` and
`queue add`. When all are, the command says
`Nothing to do: every package is installed already.`, or `Nothing to do:
none of the packages is installed.` for `remove`. A single package is
named, as in ``Nothing to do: `cowsay` is installed.``
A removal warns about an installed package that still needs what is to go,
as pacman then refuses the whole removal, also through `queue add`.

`install --aur` builds AUR packages. Its plan starts with the build files of
each package, which the command shows and asks about: type `y` and press
Enter to build. `--yes` does not skip that question, and `--json` refuses
such a plan, as it cannot ask. The command exits with 5 when paru gives no
build order for a package, and names the package and the reason. A package
that conflicts with an installed one exits with 8 and names the installed
package. When the helper cannot use the build folder, the command says so
with a warning, and paru builds the package the old way. See
[Install from the AUR on the command line](packages.md#install-from-the-aur-on-the-command-line).

### Kernels

For example:

```console
$ garuda-toolbox kernels install linux-lts
$ garuda-toolbox kernels headers linux
$ garuda-toolbox kernels remove linux-zen
```

`install` adds a kernel, which is used after the next restart. `remove` removes
an installed one, but never the running kernel. `headers` installs the headers
of an installed kernel, which DKMS needs to build modules for it. Headers count
only in the version of their kernel, in `kernels list` and `dkms list` too. For a
kernel older than the repository's, `headers` is refused with exit code 8:
update first. `headers` of a kernel that is not installed ends with exit code 5,
as `kernels default` does, and `remove` of it says `Nothing to do`.
When `GRUB_DEFAULT` names a boot menu entry of the kernel that `remove`
removes, a `warning:` line before the plan says that GRUB will start the
first entry after the removal. The plan leaves `GRUB_DEFAULT` as it is.

In `kernels list --json` the `default` of a row is `true` for the kernel the
boot menu starts first and `false` for the others. It is `null` when the boot
menu or the boot settings could not be read, so the default is unknown. With
`GRUB_DEFAULT=saved` it is `null` as well, because the saved entry lives in
grubenv, which is not read.

### Maintenance

For example:

```console
$ garuda-toolbox maintenance list
$ garuda-toolbox maintenance run clean-package-cache
$ garuda-toolbox maintenance run remote-full-fix
$ garuda-toolbox maintenance run rank-mirrors
$ garuda-toolbox maintenance reset list
$ garuda-toolbox maintenance reset bash fish
```

`maintenance list` prints every task and repair of the Maintenance page
with its id and what it does, and marks those that are not available here
and those that ask first. Under `--json` each row holds `id`, `available`,
`asks_first` and `description`. `maintenance run <id>` runs one now, as its **Run Now** button
does. The tasks that reinstall packages, remove them or throw settings away
(marked "asks first") want their id typed instead of `y`, or `--yes`.
`maintenance run remove-orphans` without orphans says `Nothing to do: no
package is an orphan.`, and `remove-database-lock` without a lock says
`Nothing to do: pacman's database is not locked.`, both with exit code 0.
A step that failed because pacman could not lock its database ends with
the hint to run `remove-database-lock`, under `--json` in the `hint` of the
`error` line. That task leaves the lock alone while
a program still holds it. pacman's own advice deletes the file without
that check.

`maintenance run health-check` and `health-fix` end with exit code 0 when
`garuda-health` finds something: its report lists the findings, followed by
`exit code 1: garuda-health found something, see its report`. Any other
exit code of `garuda-health` is a failure, exit code 1.

`maintenance run rank-mirrors` is the page's **Refresh Chaotic-AUR
mirrors**: `rate-mirrors` ranks the mirrors by speed, then the fastest are
saved as root. If `rate-mirrors` is missing, its package is installed first.
Ranking takes a few minutes, and `Ctrl+c` ends it without a change of the
list. `--dry-run` ranks nothing, so its plan names no
number of servers.

`maintenance run chroot` opens a root shell inside the Garuda Linux installed
on the computer, as **Repair an Installed System** does on Home of the live
system. `exit` leaves it. `maintenance list` marks it as not available where
`garuda-chroot` is not installed.

`maintenance reset list` prints the **Application Settings** that
`/etc/skel` holds, each with the files in your home folder it replaces.
`maintenance reset <id>...` shows a plan with a step for each setting and a
`copy` line for each file, asks, and copies Garuda's
defaults over them. Each replaced file is kept as a backup beside it, named
with the local date and time. A file your home folder lacks is marked
`(new)` and needs no backup, and the last line counts the new files apart,
as in `Reset 2 files (2 new).` A file that equals its copy in `/etc/skel`,
permissions included, is left out, and when all are equal the command says
`Nothing to do: the settings are the defaults already.`

### Users and groups

For example:

```console
$ garuda-toolbox users add grace --full-name "Grace Hopper" --admin
$ garuda-toolbox users edit ada --shell /usr/bin/fish --add-group docker
$ garuda-toolbox users edit ada --home /home/lovelace --move-files
$ garuda-toolbox users password ada
$ garuda-toolbox users lock guest
$ garuda-toolbox users remove guest --delete-home
$ garuda-toolbox groups add media
```

`users add` creates the account and sets its password at once. The password is
never an argument: it is asked twice on the terminal without echo, or read from
the first line of standard input with `--password-stdin`. Without a terminal
and without `--password-stdin` the command ends with exit code 4, after it
checked the account. `--dry-run` asks for
no password, as does `users password --dry-run`. `--admin` puts the
account into `wheel`, and is refused on a system without that group, as the page
offers no **Administrator** switch there. `--group` puts it into further groups.
`users edit` changes the full name, the login shell (one of `/etc/shells`), the
groups and the home folder, and without one of its options it is a usage
error with exit code 2. `--remove-group` with the primary group of the account ends
with exit code 8. `lock` and `unlock` lock and unlock the password.
Locking a locked account or unlocking an unlocked one says, for example,
`Nothing to do: <user> is locked already.`
and ends with 0.
`remove` keeps the home folder unless `--delete-home` is given, which wants the
account's name typed. A home folder outside `/home` and `/srv` is not deleted:
`--delete-home` ends with exit code 8 there.
The account running the command can be neither locked nor
removed, as on the page, which is refused before a password is asked. A system account (user ID outside 1000 to 60000)
gets no password, lock or unlock, exit code 8, before a password is asked.

### Languages

For example:

```console
$ garuda-toolbox locales enable de_DE.UTF-8
$ garuda-toolbox locales system de_DE.UTF-8
$ garuda-toolbox locales packs list
$ garuda-toolbox locales packs install firefox-i18n-de
```

`enable` and `disable` switch a locale in `/etc/locale.gen`. The system's
own locale stays enabled, and so does a locale that an `LC_*` line of
`/etc/locale.conf` uses: `disable` refuses it with exit code 8 and names the
lines. `system` makes a locale the system's language. The locale must be
enabled first with `enable`, else `system` ends with exit code 8. A name
that is no locale of `locales list` ends with exit code 5. `packs` lists, installs and removes the translations of
installed programs for the enabled locales.

### Boot options and DKMS

For example:

```console
$ garuda-toolbox boot show
$ garuda-toolbox boot entries
$ garuda-toolbox boot set default gnulinux-simple-1
$ garuda-toolbox boot set timeout 3
$ garuda-toolbox boot set quiet off
$ garuda-toolbox boot set background none
$ garuda-toolbox boot set plymouth bgrt
$ garuda-toolbox boot param add nowatchdog
$ garuda-toolbox kernels default linux-lts
$ garuda-toolbox dkms list
$ garuda-toolbox dkms build --kernel linux-lts
```

`boot set` takes the page's settings: `default` (an id of `boot entries`),
`timeout` (0 to 300 seconds, or -1 to wait for a key), `remember`,
`submenus`, `os-prober`, `quiet`, `splash`, `mitigations-off` and `sysrq`
(`on` or `off`), `background` and `theme` (a full path or `none`) and
`plymouth` (a theme).
An id that `boot entries` does not list, such as `saved` or a position,
is refused with exit code 5, with the closest id as a hint when one is close. Use
`boot set remember on` to boot the last entry. While it is on, `boot set
default` is refused with exit code 8, as the page's **Default entry**
cannot be changed then. Run `boot set remember off` first. A `background` or `theme`
file that does not exist is refused with exit code 5, and so is a `plymouth`
theme that is not installed. A timeout that is no number or out of range, a
switch that is not `on` or `off`, and a path or theme name that the file's rules
refuse (such as `../../etc/passwd`), are usage errors with exit code 2.
Each change writes `/etc/default/grub` and generates the boot menu again.
On systemd-boot, `boot set` writes `loader.conf` instead and takes
`default` (an id of `boot entries`, `saved` or `none`), `timeout` (seconds,
`menu-force`, `menu-hidden` or `none`), `remember`, and `editor`,
`auto-entries` and `auto-firmware` (`on`, `off` or `none`). The GRUB settings
are refused there, and the systemd-boot ones on GRUB. On systemd-boot,
`quiet`, `splash`, `mitigations-off`, `sysrq` and `boot param` change
`/etc/kernel/cmdline`, `plymouth` sets the theme, and both build the kernel
images again. `boot param remove` refuses `root`, `rootflags` and `rw`.
`boot param remove` of a name without a value, such as `loglevel`, removes
that parameter whatever its value, every time it is set. With a value, such
as `console=ttyS0`, it removes that one alone. `boot param add` adds the
parameter as written and leaves other values of the same name, since some,
such as `console=`, are meant to be given more than once.
`boot show` also names the Plymouth theme, on GRUB and systemd-boot alike.
In `boot entries --json` each entry has `id`, `title` and `parent`, the
title of the GRUB submenu it sits in. `parent` is `null` for an entry
outside a submenu and on systemd-boot.

On GRUB, `boot show` prints the timeout as the page offers it: a
`GRUB_TIMEOUT` above 300 as `300`, and any negative one as `-1`. The text
and `--json` both show that value, not the number in the file. A
`background`, `theme` or `plymouth` that the system does not name is
`none` in the text and `null` in `--json`.
`kernels default` makes an installed kernel's entry the default. On systemd-boot
it takes the kernel's image, saved by its kind (`garuda-*-garuda.efi`), and
refuses a kernel without an image.
`dkms list` shows what `dkms status` says, and a `missing` row for each
module dkms has no build of for an installed kernel with headers, as the
Kernels page does. `dkms build` builds every module an installed kernel with
headers lacks, or only those of `--kernel`, which ends with exit code 5 for a
kernel that is not installed.

### Config files

For example:

```console
$ garuda-toolbox configs list
$ garuda-toolbox configs show pacman-config
$ EDITOR=nano garuda-toolbox configs edit pacman-config
```

`configs edit` opens the file in your editor (`$VISUAL`, else `$EDITOR`,
else micro, nano or vi), right in the terminal, as a private copy. After the
editor ends, the changes are printed and saved once you agree: a file of the
system through the password dialog, a file of your home folder with your own
rights and its previous version kept in
`~/.local/state/garuda-toolbox/backups`. A file that changed meanwhile is
not overwritten. When the save fails, for that or another reason, such as a
refused password, the
private copy stays and a `hint:` line names its path and how long it stays:
until you log out, or only until the next edit or start of the window. Copy
what you want to keep. Files the page only shows are never
edited, and neither is a
file of your home folder whose link leads into a folder you cannot write: the
edit is refused with exit code 8 before the editor opens. Without a
terminal no editor starts and the exit code is 4.

`$VISUAL` and `$EDITOR` only pick one of these editors by the name of the
program: micro, nano, vim, nvim, vi, helix or hx, emacs, ne, joe and mcedit.
Arguments and folders in the value are left out. A value that names
another program, such as `kate` or `code --wait`, or an editor that is not
installed, is passed over with a warning that names the editor used
instead:

```text
warning: $EDITOR is `kate`, which configs edit does not start, using micro instead
```

`configs show` and `configs edit` end alike when the file cannot be read:
exit code 6 after a refused password, 5 for a file that does not exist,
and 8 for a file the page refuses as well. A file larger than 1 MiB, such
as `/etc/hosts` with hblock on, is one of those: the message names its
size, and a pager such as `less /etc/hosts` shows it.

### Configuration files to merge

For example:

```console
$ garuda-toolbox merges list
$ garuda-toolbox merges show /etc/pacman.conf.pacnew
$ garuda-toolbox merges resolve /etc/pacman.conf.pacnew --take-new
$ garuda-toolbox merges resolve /etc/locale.gen.pacsave --keep
```

`merges list` names the `.pacnew`, `.pacsave` and `.pacorig` files
`pacdiff -o` finds, with how many changes each brings. A file only root may
read shows as not read there. `merges show` prints the changes from the
file in use to the copy, and asks for the password when only root may read
them. `merges resolve --keep` removes the copy, `--take-new` puts it in the
file's place and keeps the old file in `/var/lib/garuda-toolbox/backups`.
A snapshot is taken first where snapper is set up. An older save
(`.pacsave.1`) and a copy that equals its file only take `--keep`. Copies of
files the toolbox never opens, such as `/etc/shadow.pacnew`, are listed to
be merged in a terminal. Picking single changes is done in the window, see
[Home](home.md). When a file cannot be read, `merges show` and
`merges resolve` end with the exit codes of `configs show`.

In `merges list --json` a row's `id` is the copy's path, which `merges show`
and `merges resolve` take, and `file` the file it belongs to. The `state`
of a copy is `differs`, with the count
in `changes`, `same`, `current-gone`, `older-save`, `unread` when only root
may read it, or `terminal-only`.

### Network

For example:

```console
$ garuda-toolbox network show
$ garuda-toolbox network radio wifi off
$ garuda-toolbox network drivers blacklist r8169
$ garuda-toolbox network drivers unload r8169
$ garuda-toolbox network public-address
$ garuda-toolbox network ping garudalinux.org --count 4
$ garuda-toolbox network traceroute garudalinux.org
```

`show` prints the connection, the radios and the network services of the
Status tab: NetworkManager, ConnMan, Bluetooth and GeoClue, each one that
is installed with its state. Under `--json` `services` holds an `id` and a
`state` for each: `running`, `failed`, `starting`, `stopping`, `reloading`,
`cleaning-up`, `refreshing`, `on-demand` or `stopped`. When systemd does not
answer, `services` is empty and `unread` names `services`. When
NetworkManager does not answer, `interfaces` is empty and `unread` names
`interfaces`.
`radio` switches Wi-Fi, Bluetooth or flight mode at once, after the same
question as every change, so it takes `--yes`, `--dry-run` and `--json`.
`drivers blacklist` keeps a driver from loading at the next start.
`drivers allow` lets it load again. `drivers load` and `drivers unload`
do it now, until the next start, as the driver's **Load** and **Unload**
buttons do. All four take only a driver of `drivers list` and end
with exit code 5 for another module. `public-address` asks geoip.kde.org,
as the page's **Show Public Address** does, and nothing is kept. `ping` and
`traceroute` run in the terminal and change nothing. They print the
program's own text, so `--json` is refused as a wrong argument with exit
code 2, as for `diagnostics`.

### System Tweaks

For example:

```console
$ garuda-toolbox tweaks list
$ garuda-toolbox tweaks dns cloudflare
$ garuda-toolbox tweaks wifi-backend iwd
$ garuda-toolbox tweaks hblock on
$ garuda-toolbox tweaks update-flag update-aur on
```

`tweaks list` prints the DNS servers, the Wi-Fi backend, hblock and each
option of garuda-update as they are now. The other commands change one of
them, as the page's choices do, and `queue add` queues them. Under
`--json` a row's `id` is the one word that names its tweak, such as
`update-aur` for the row `update-flag update-aur`. The `dns` row's value
is `default`, `google`, `cloudflare`, `quad9`, or `custom` and the address
of a server of no known provider, such as `custom 192.168.5.2`. The login
shell is `users edit <user> --shell`.

### Boot Repair

For example:

```console
$ garuda-toolbox bootrepair show
$ garuda-toolbox bootrepair regenerate /dev/nvme0n1p2
$ garuda-toolbox bootrepair reinstall /dev/nvme0n1p2 --target /dev/nvme0n1p1
```

On the live ISO, `show` lists the installed systems and boot targets
found. Its `LABEL` column, `name` in `--json`, is the filesystem label of a
system, empty and `null` for a filesystem without one.
`regenerate` builds a system's boot files again, `reinstall` installs its
boot loader again, GRUB or systemd-boot, onto the EFI system partition (or
GRUB onto the disk on a BIOS machine). Without `--target` it takes the usual
one. A locked system's passphrase is asked without echo, or read from
standard input with `--passphrase-stdin`. A system on btrfs or an encrypted partition is
repaired in Garuda's `@` subvolume. Use `--layout plain` when it lies at
the top of the partition instead. A repair with `--layout plain` that finds
the subvolume `@` at the top stops and names `--layout subvolume`. A failed
repair unmounts and locks only what it mounted and unlocked. A disk the running system uses is never
touched. `--boot-repair` lets it run on an installed system, for testing,
together with `--trust-disk`. Both go after the command, as in
`garuda-toolbox bootrepair regenerate /dev/sda2 --boot-repair
--trust-disk`. Before the command, `--boot-repair` opens the window.

### Setup Assistant and settings

For example:

```console
$ garuda-toolbox setup list
$ garuda-toolbox setup apply firefox strawberry-player
$ garuda-toolbox settings list
$ garuda-toolbox settings set update-check 30
$ garuda-toolbox settings set start-at-login on
$ garuda-toolbox settings set dark-scheme nord
```

`setup apply` turns several of the assistant's choices on in one plan, as its
summary does. `settings` reads and writes the app's own settings: `language` (a
language the app has texts for, such as `de-DE`, or `system`),
`start-at-login`, `update-check` (5 to 1440 minutes or `never`),
`user-services`, `copy-reports`, `aur`, `blur-desktop`, `log-level`, `dark-scheme` and
`light-scheme` (a colour scheme of that mode, such as `nord` or
`catppuccin-latte`, or `system` for the desktop's colours).
`settings get <setting>` prints one value, with `--json` as the object
`settings list --json` holds for it, such as
``{"schema": 1, "id": "language", "value": "system", "description": "A language the app has texts for, such as `de-DE`, or `system`"}``.
`settings set` changes its one
setting and keeps the rest of the file, without a question. With
`--dry-run` it checks the value and prints the change as a plan without
writing it. A setting that has the value already says
`Nothing to do: log-level is debug already.` and exits 0.
A value out of range or a language without texts is refused with exit code
2, and the message lists what the setting takes. It refuses a file it cannot
understand, even a single value of it, and leaves the file as it is, also
with `--dry-run`. `get` and
`list` show the defaults in place of what they cannot read, with a warning.
The window and the command line share one settings file. A change in the
window's Settings page writes its one setting too, so a change made here stays.
A running window shows a change made here at its next start. Theme and motion are
kept with the window and only changed there.

## Output options

These go before or after the command, as `-v` does:

| Option                        | What it does                                                                                  |
| ----------------------------- | --------------------------------------------------------------------------------------------- |
| `--color auto\|always\|never` | Colour. `auto` colours a terminal, `always` colours a pipe too and `never` leaves colour out. |
| `--width <columns>`           | Cuts long cells to this width, even in a pipe.                                                |
| `-q`, `--quiet`               | Leaves out the spinner and the `hint:` lines. Errors stay.                                    |

Without `--color`, `CLICOLOR_FORCE` or `FORCE_COLOR` set to a value other
than `0` colours a pipe. `NO_COLOR`, `CLICOLOR=0` and `TERM=dumb` turn
colour off on a terminal, unless one of the two force variables asks for
it. A terminal's width comes from `COLUMNS` when it is set, else from the
window size. A pipe gets long cells whole, as before.

A change ends with its steps and the time the whole run took, such as
`◆ Done · 2 steps in 12.6s`. When the helper runs in test mode, where no
step runs, it ends with `◆ Test mode, nothing was changed · 2 steps in 0.1s`.
A dry run ends after the plan, with the hint
`run it without --dry-run to carry it out`.

`garuda-toolbox completions <shell>` prints the completion hook for bash,
elvish, fish, powershell or zsh, the same one the package installs. The hook
asks `garuda-toolbox` for the names at each `Tab`, so a saved copy stays
current:

```console
$ garuda-toolbox completions bash > ~/.local/share/bash-completion/completions/garuda-toolbox
$ garuda-toolbox completions zsh > ~/.zfunc/_garuda-toolbox
```

`garuda-toolbox help <command>` prints the long help of one command, such
as `help users add`, coloured as `--help` is. Completion of the system's
names keeps them for ten seconds in `$XDG_CACHE_HOME`, so a `Tab` right
after another one is quick. The AUR's names stay there until its copy changes.

## Environment variables

The man page lists these too:

| Variable                        | What it does                                                                                                                                                                     |
| ------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `GARUDA_TOOLBOX_PAGER`          | The pager for lists and shows, ahead of `PAGER`. Empty or `cat` prints directly.                                                                                                 |
| `PAGER`                         | The pager when `GARUDA_TOOLBOX_PAGER` is unset. Without either, `less -FRX`.                                                                                                     |
| `LESS`, `LV`                    | Given to the pager as `FRX` and `-c` when unset, so the colours stay.                                                                                                            |
| `NO_COLOR`                      | Any value but an empty one leaves colour out.                                                                                                                                    |
| `CLICOLOR`                      | `0` leaves colour out.                                                                                                                                                           |
| `CLICOLOR_FORCE`, `FORCE_COLOR` | A value other than `0` colours a pipe too, and wins over `NO_COLOR`, `CLICOLOR` and `TERM`.                                                                                      |
| `TERM`                          | `dumb` leaves colour and the spinner out.                                                                                                                                        |
| `COLUMNS`                       | The terminal's width, which long cells are cut to. `--width` comes first.                                                                                                        |
| `GARUDA_TOOLBOX_GLYPHS`         | The glyphs of plans, lists and the spinner: `nerd`, `unicode` or `ascii`. Without it they follow the font and the locale.                                                        |
| `VISUAL`, `EDITOR`              | The editor of `configs edit`, see [Config files](config-files.md).                                                                                                               |
| `XDG_CACHE_HOME`                | Where completion keeps the system's names, `~/.cache` without it.                                                                                                                |
| `HOME`                          | Your home folder. Without an absolute one every command and the window end with an error and exit code 1.                                                                        |
| `XDG_STATE_HOME`                | The folder of the queue, `~/.local/state` without it.                                                                                                                            |
| `COMPLETE`                      | Set by the completion hooks: the program answers the completion request of that shell and exits.                                                                                 |
| `GARUDA_TOOLBOX_LOG`            | Replaces the log level of the settings, in the filter syntax of tracing, such as `debug`. The window then writes all of its log to standard error, not only warnings and errors. |

`--color always` and `--color never` win over every colour variable.

## For scripts

Command line output is English, whatever the language of the session.
`--json` carries ids, numbers and English words only, so a script reads
the same values on every system.

`--json` prints the same facts as the text, as JSON. Every object starts
with `"schema": 1`, the version of its field names. A later version that
renames a field raises it. The field names follow one pattern:

- `id` is what a row is known by, the name the commands take: a unit, a switch,
  an app, a package, a kernel, a locale, an account, a group, a setting, a page,
  a guide page, a DKMS module, a driver, a configuration file, a disk of Boot
  Repair, a change in the queue or a check of `doctor`, such as `polkit-agent`.
- `name` is the English display name of a row that has one besides its id, such
  as a switch, a locale, a page, a configuration file, an account (its full
  name, `null` when it has none) or a check of `doctor`.
- `state` names a row's current condition in one word, such as `installed` for a
  DKMS module (dkms's own words, or `missing` for a kernel dkms has no build
  for). A fact of `status` has a `state` too, which
  tells whether it could be read: `ok` with its `value`, `unavailable` when this
  system does not have it, or `failed` with its `cause`, the words of what
  failed.
- States that need more than one word, or a yes or no, have names of their own:
  `on` for switches and apps (`true`, `false`, or `null` when it could not be
  read), `active` and `sub_state` for services (systemd's own words, such as
  `active` and `running`) and `result` for the checks of `doctor` (`ok`,
  `problem`, `optional` or `unknown`).
- A field without a value is `null`, such as `background` and `theme` of
  `boot show` without them, or `kernel` of a DKMS module built for no kernel.

For example, `status --json`:

```json
{
  "schema": 1,
  "updates": {
    "state": "ok",
    "value": [{ "id": "firefox", "from": "143.0-1", "to": "144.0-1" }]
  },
  "aur_updates": { "state": "unavailable" },
  "files_to_merge": { "state": "ok", "value": [] },
  "last_update_days": { "state": "ok", "value": 3 },
  "health": { "state": "ok", "value": [] },
  "restart_needed": { "state": "ok", "value": false }
}
```

A list prints one object with its rows in `rows`, an array, also with one
row or none. `doctor` is a list of its checks. Everything else, such as
`status`, the `show` commands and `settings get`, prints one object with
its fields. `network public-address` prints the address in `address`. For
example `services list --json`:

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

A check of `doctor --json`:

```json
{
  "id": "polkit-agent",
  "name": "polkit agent",
  "result": "unknown",
  "text": "none found: the window may not be able to ask for the password, the command line asks in the terminal",
  "hint": "start your desktop's polkit agent, such as polkit-kde-agent or polkit-gnome"
}
```

### Errors

An error is one line on standard error that starts with `error:`, and a
`hint:` line under it when something helps. Every command, a wrong option
or page included, says it this way, except under `--json`. `--quiet`
leaves the hint out. For example:

```text
error: `nowhere` is no page
hint: `garuda-toolbox pages` lists the page ids
```

A failed read under `--json` keeps the `error:` and `hint:` lines out.
Standard output holds the JSON alone or nothing, and standard error one
JSON object per error, each on a line of its own, once the exit code is
known:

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

`message` says what went wrong, `hint` what helps and `detail` holds the
program's own words. The last two are left out when there are none.
`code` is the exit code the command ends with and `reason` its name (see
[Exit codes](#exit-codes)). A change under `--json` that is refused
before anything runs gives the same object, and so does a failure outside
its plan, such as a queue that could not be saved or a mirror ranking
that failed. The errors of its plan's run are JSON Lines on standard
output instead, as the next section describes.

A note that does not stop a read, such as the sudo fallback of a root
read, goes to standard error as one object per note. It is printed when
it happens, not with the errors at the end:

```json
{
  "schema": 1,
  "warning": {
    "message": "pkexec is not available, asking through sudo"
  }
}
```

The same object stands for an error that comes before any command runs,
when `--json` is among the arguments: a wrong option or argument (`code`
2, `reason` `usage`, clap's last tip or the command's `--help` as the
`hint`) or a wrong start option of
the window. When the arguments cannot be parsed, `--json` is looked for
in them as written, up to a `--`. Lost output, such as a full disk behind
a redirect or a closed standard output (`>&-`), gives the object too, also
for a change, since its standard output is gone. `--help` and `--version`
print as always, but lost output ends them with an `error:` line and exit
code 1. Lost output always ends a command with exit code 1. When a change
itself ended well, the error's hint says `the change itself ended well,
only its output is lost`, so a script knows the change was made.

### JSON Lines

`settings set`, `queue add`, `queue remove` and `queue clear` change no part
of the system, only the app's own files, and refuse `--json` with exit code 2.

A change under `--json` wants `--yes` or `--dry-run`, since it cannot
ask. Without either it prints nothing on standard output and the error
object above on standard error, with `code` 4. Else it prints one JSON
object per line on standard output and nothing else there. Its notes,
such as the one after `Ctrl+c`, are `warning` lines of that output. Each
line has `"schema": 1` and an `event`:

| `event`    | Fields                                            | When                                                         |
| ---------- | ------------------------------------------------- | ------------------------------------------------------------ |
| `plan`     | `steps`: an array of `{"step", "command"}`        | First, the whole plan. `steps` is empty when nothing is due. |
| `started`  | `step`, `of`, `command`                           | A step starts.                                               |
| `output`   | `step`, `line`                                    | A line of the program's output, without its line break.      |
| `finished` | `step`, `outcome`, `seconds`                      | A step ended.                                                |
| `error`    | `message`, `hint` and `detail` when there are any | Something went wrong, such as a closed password dialog.      |
| `warning`  | `message`                                         | A note that does not stop the change, any time, even first.  |
| `done`     | `ok`: `true` when every step ended well           | Last.                                                        |

`step` counts from 1 in the order of the plan, `of` is the number of
steps and `command` an array of the step's command lines, in the order
they run. A shell change, for example, first checks `/etc/shells`, then
runs `chsh`. `outcome` is
`done`, `failed`, `cancelled` or `skipped` (a dry run of the helper, or
a step with nothing to do). `seconds` is how long the step took, to the
millisecond. `hint` says what helps and `detail` holds the program's own
words, as in the errors of a read.

- `--dry-run` prints the `plan` line alone.
- A change that would do nothing prints a `plan` without steps and
  `done` with `ok` `true`, and ends with 0.
- A change that did not finish, such as one with a failed step, prints
  an `error` line with `the change did not finish` before `done`. A
  cancelled change prints none.
- A change refused before its plan, such as an unknown name or a click
  the page refuses, prints nothing on standard output and the error
  object on standard error, with the refusal's exit code.
- A change with a step that asks questions while it runs, such as
  paru's, is refused before it runs: the error object on standard error,
  and exit code 4. Leave out `--json` and answer them in a terminal.
- `maintenance reset` has one step per setting, with a `copy` line for
  each file it replaces. It prints the `plan` and `done` lines without
  `started` or `finished`. Settings it could not reset are named in an
  `error` line before `done`.

For example, a restart of `sshd.service`:

```json
{"schema":1,"event":"plan","steps":[{"step":1,"command":["systemctl restart -- sshd.service","systemctl show --property=Id,ActiveState,Type -- sshd.service"]}]}
{"schema":1,"event":"started","step":1,"of":1,"command":["systemctl restart -- sshd.service","systemctl show --property=Id,ActiveState,Type -- sshd.service"]}
{"schema":1,"event":"finished","step":1,"outcome":"done","seconds":0.412}
{"schema":1,"event":"done","ok":true}
```

For example, a note that pkexec is not available and sudo asks instead:

```json
{
  "schema": 1,
  "event": "warning",
  "message": "pkexec is not available, asking through sudo"
}
```

`status --watch --json` prints JSON Lines too: each line is one object of
the shape `status --json` has, `schema` included.

### Exit codes

The codes and their reasons keep their meaning in later versions. The
reason is the `reason` of a read's JSON error.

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

A read that prints an `error:` line ends with 1 or a code above it, also
when it printed what it could read. `status` ends with 1 when a part
could not be read and nothing needs attention. When something needs
attention, 9 wins over 1. `status
--watch` ends with 0 when `Ctrl+c`, `Ctrl+\`, `SIGTERM` or `SIGHUP` ends it. 7 and 10
are no longer given: 7 meant a change that would do nothing, which ends
with 0, and 10 a cancelled change, which ends with 130, 131, 143 or 129.
