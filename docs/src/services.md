# Services

**Services** lists the system's services, or your own (user) ones, and
lets you start, stop and set them up. A service here is a background program,
a socket that waits for a connection or a timer. systemd calls them "units".
Its other kinds, such as mounts, are not listed.

![The Services page with its rows](images/services.png)

## Finding a service

- The tabs **System** and **User** beside the page title switch between the
  system's services and the ones of your own session. **Settings** can open
  the page on **User**.
- Type in the search field at the top to filter by name or description. The
  button at its end clears the search.
- The chips above the list pick which services it shows, one at a time.
  Each chip counts the services it would list for the current search:

  | Chip         | Lists                                                                                  |
  | ------------ | -------------------------------------------------------------------------------------- |
  | **Running**  | Services that are neither stopped nor failed (the default)                             |
  | **Enabled**  | Services that start at boot, or at login on **User**                                   |
  | **Disabled** | Services that could start at boot or at login but do not. Static services are left out |
  | **Masked**   | Services that cannot be started at all                                                 |
  | **Inactive** | Services that are stopped and did not fail                                             |
  | **Failed**   | Services that failed                                                                   |
  | **All**      | Every service                                                                          |

  `services list --running`, `--enabled`, `--disabled`, `--masked`, `--dead` and
  `--failed` on the command line list the same services.

- **Sort by** at the top orders the list by **Name** (the
  default) or **Problems first**. With **Problems first** the failed services
  come first, then those that are starting, stopping or reloading, then the
  running ones grouped by what they do, then the stopped ones. Services in
  the same state stay in the order of their names.
- **Read Again** (the round arrow beside the tabs, or `F5`) reads the list
  again.

The list follows changes as they happen, also when something outside the
app starts or stops a service.

Each row shows the service's file name first and its description below. A
description that is too long for the row ends in `…`. Point at it to read more
of it. Beside the name, a coloured dot and a word say whether the service runs
(**Running**, **Stopped**, **Failed**, …). The switch at the right says whether
it starts by itself. Above the list the switches are captioned **At boot** on
**System** and **At login** on **User**, because your own services start with
your session.

Services that cannot be switched on the usual way have a second word beside
their state. Point at it, or move the keyboard focus to the row, to see what it
means. The switch is greyed out for a static, a temporary and a masked service.

| Word                   | Meaning                                                                           |
| ---------------------- | --------------------------------------------------------------------------------- |
| **Static**             | Cannot be enabled. It starts when another service needs it                        |
| **Indirect**           | Starts through another service or a timer                                         |
| **Generated**          | Made by systemd from another file, for example `/etc/fstab` or an autostart entry |
| **Masked**             | Blocked: it cannot be started at all, not even by another one                     |
| **Masked at runtime**  | Blocked by a program or by systemd at boot, see below the table                   |
| **Linked**             | Its file lies outside the service folders and is linked in                        |
| **Alias**              | Another name of a service listed under its own name                               |
| **Temporary**          | Made by a program while it runs, gone after a restart                             |
| **Unreadable file**    | systemd could not read its file                                                   |
| **File state unknown** | systemd runs it but has no file for it, for example as the file was deleted since |

A template, such as `getty@.service`, is not listed. The services made from it
are, such as `getty@tty1.service`, each with its own switch. One that is enabled
shows while it is stopped too.

A mask made at runtime is a link in `/run`, which **Unmask** cannot lift. It
ends when the program behind it takes it back, or with a restart unless
systemd sets it again at boot. One made by hand goes with
`sudo systemctl unmask --runtime <service>`, and with
`systemctl --user unmask --runtime <service>` for a user service.

Where systemd knows more than "runs" or "does not run", the row adds it in
brackets:

| The row says          | Meaning                                                           |
| --------------------- | ----------------------------------------------------------------- |
| `Active (finished)`   | A one-time job that did its work. No process is left, as expected |
| `Running (listening)` | A socket that waits for a connection and then starts its service  |
| `Running (waiting)`   | A timer that waits for its moment                                 |
| `Failed (restarting)` | A service that failed and is started again by systemd             |
| **Unknown state**     | A state newer than this app                                       |

A plain **Running**, **Stopped** or **Failed** means there is nothing to add.

## Acting on a service

At the right of each row, the switch queues whether the service starts at
every boot, or at every login on **User**. Left of it, the button with three
dots opens the row's actions. Its tooltip names the service. With the
keyboard, press the `Menu` key or `Shift+F10` on the row. `Space` flips the
switch. The menu has two parts.

Under **Now**, the actions run at once and show their output in the
Console:

| Action        | What it does                                                                              |
| ------------- | ----------------------------------------------------------------------------------------- |
| **Start**     | Starts the service now. Greyed out while it runs                                          |
| **Stop**      | Stops it now. Greyed out while it is stopped                                              |
| **Restart**   | Stops and starts it                                                                       |
| **Reload**    | Asks a running service to reload its configuration. Greyed out for one that cannot reload |
| **Show Logs** | The last 500 lines of its log                                                             |
| **Copy Name** | Copies the file name of the service                                                       |

After a start or a restart the app watches for a service that fails at
once. The Console then shows the start as failed and names the service, and
**Show Logs** says why. Only a service that does not report when it is ready
(`Type=simple`, `exec` or `idle`) is watched for a second. Any other is
checked once. A service that **Apply** enables and starts is watched the
same way. A service that fails later shows only its new state in the
list.

When the unit file changed since systemd read it, a start or a restart still
uses the older one. The Console then says so and names the command that reads
the new one: `sudo systemctl daemon-reload`, or
`systemctl --user daemon-reload` for your own services. Run it in a terminal,
then restart the service.

Two changes go into the queue, as on Components. **Apply** makes them with
one password for everything queued:

| Control                                                 | What it does                                                          |
| ------------------------------------------------------- | --------------------------------------------------------------------- |
| The switch, **At boot** or **At login**                 | Starts the service at every boot or login, and now, or stops both     |
| **Mask** / **Unmask**, under **With Apply** in the menu | A masked service cannot be started at all, not even by other services |

While a change waits, the row says so, for example **Masks with Apply**.
Turning the switch back, or picking the same menu entry again, takes the
change out of the queue.

**Mask** is greyed out for a service defined by a file of its own in
`/etc/systemd/system`, or in `~/.config/systemd/user` for your own services:
systemd puts the mask in that same place and refuses. Turn its switch off
instead, or remove the file.

It is greyed out too while the row says **Enables with Apply**, as a masked
service cannot be enabled. Turn the switch back first.

A service whose package waits for its removal cannot be switched on, as the
service goes with the package. The page names the package: take its removal
back first. The other way round, Packages refuses to remove a package while
its service waits to be enabled, and names the service.

When the unit file of a service is deleted outside the app, the waiting change
of its switch leaves the queue as soon as the app reads the system again, and a
note names it. While a package install or an AUR build is queued the change
stays, as the package may bring the file.

System services need your password. Your own (user) services do not.

Stopping, restarting or masking a service the session lives on (the login
screen, NetworkManager, the password dialog's polkit, the system bus or
systemd-logind) asks first, with the risk named and a red button. Turning its
switch off asks the same, as **Apply** then stops it too.

## When the list stays empty

- **systemd is not reachable** means the app could not talk to systemd,
  for example inside a container.
- **You are not allowed to read the services** means the system refused
  the request.
- **The services could not be read** means the request failed for another
  reason.

**Read Again** under the message tries again. When a list was read before,
it stays and the reason shows in a banner above it, with **Read Again**.
**No service matches.** means the search or the picked chip hides
everything. When the search finds services under **All**, a button such as
**Show All 3 Matches** picks **All** and keeps the search. The ✕ in the
search field empties it.

Screen readers announce a failed service, and the state of the service the
keyboard is on whenever it changes.

## See also

- [Review and apply changes](applying.md)
- [The Console](console.md)
- [The command line](cli.md)
