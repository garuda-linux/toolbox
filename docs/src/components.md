# Components

**Components** adds support for hardware and features, such as sound, printers,
Bluetooth, firewalls, containers and virtual machines.

![The Components page with its rows and their buttons](images/components.png)

## Turn a feature on or off

1. Find the row. The buttons above the list show one section at a time, and
   **Search this page** finds a row by its name or description.
2. Click **Install** or **Enable**. To turn a feature off, click **Remove** or
   **Disable**.
3. [Apply your changes](applying.md).

Until you apply, **Unqueue** takes the change back.

There are three kinds of rows:

| Row     | What it changes                                                                                                   |
| ------- | ----------------------------------------------------------------------------------------------------------------- |
| Package | Installs or removes a program                                                                                     |
| Service | Starts a background program now and at every boot, see [Services](services.md)                                    |
| Group   | Gives your account access to a feature, see [Users and groups](https://wiki.archlinux.org/title/Users_and_groups) |

> [!NOTE]
> If you change a group, log out and in again for it to take effect.

## If a button is greyed out

Some rows need another one first. For example, the
[Docker](https://wiki.archlinux.org/title/Docker) service needs Docker itself.
The row then says **Needs …** with the name. Install that one first, or add it
to the queue.

If you remove something that other rows need, those are taken out of the queue
as well.

## When the state of entries could not be read

If a message at the top says that the state of some entries could not be read,
their buttons may be wrong. Click **Read Again**. If the message stays, see
[Something could not be read](troubleshooting.md#something-could-not-be-read).

## If a row is missing

Packages only show if your system can install them. See [Why some apps are
missing](discover.md#why-some-apps-are-missing).

## See also

- [Gaming](gaming.md)
- [Services](services.md)
- In the ArchWiki: [PipeWire](https://wiki.archlinux.org/title/PipeWire) for
  sound, [CUPS](https://wiki.archlinux.org/title/CUPS) for printers,
  [SANE](https://wiki.archlinux.org/title/SANE) for scanners,
  [Bluetooth](https://wiki.archlinux.org/title/Bluetooth),
  [libvirt](https://wiki.archlinux.org/title/Libvirt) for virtual machines
