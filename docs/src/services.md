# Services

**Services** starts and stops the programs that run in the background, such as
the printer service or Bluetooth, and sets which of them start with the
computer. They are managed by
[systemd](https://wiki.archlinux.org/title/Systemd).

![The Services page with its rows](images/services.png)

## Find a service

**System** at the top shows the services of the computer. **User** shows the
ones of your own session.

Type in the search field, or use the buttons above the list:

| Button       | Services                          |
| ------------ | --------------------------------- |
| **Running**  | Are running                       |
| **Enabled**  | Start by themselves               |
| **Disabled** | Do not start by themselves        |
| **Masked**   | Are blocked and cannot be started |
| **Inactive** | Are stopped                       |
| **Failed**   | Stopped with an error             |
| **All**      | Every service                     |

> [!TIP]
> If something does not work, choose **Problems first** under **Sort by**.
> Failed services then show at the top.

## Start or stop a service now

Open the menu with the three dots at the right of the row:

| Action        | What it does                                                       |
| ------------- | ------------------------------------------------------------------ |
| **Start**     | Starts the service                                                 |
| **Stop**      | Stops the service until the next boot or until something starts it |
| **Restart**   | Stops the service and starts it again                              |
| **Reload**    | Lets the service read its settings again without stopping          |
| **Show Logs** | Shows the last messages of the service                             |
| **Copy Name** | Copies the name of the service                                     |

![The menu of a running service with its actions](images/services-menu.png)

These actions run at once. If a service fails to start, click **Show Logs** in
the Console to see why.

## Start a service at every boot

1. Turn on the switch of the service. For your own services, it applies to every
   login instead.
2. [Apply your changes](applying.md).

The service also starts right away. If you turn the switch off, the service is
stopped and no longer starts by itself.

> [!WARNING]
> Some services keep your session running, such as the login screen or the
> network. The app asks before you stop one of them or turn it off, and once
> more when you apply. Save your work first.

## Block a service

A service that is turned off can still be started by another one. To prevent
this, choose **Mask** in the menu and [apply your changes](applying.md).
**Unmask** allows it again.

**Mask** is greyed out for a service whose file was added by hand. Turn off its
switch instead.

If your session needs the service, the app asks first, and [once more when you
apply](applying.md#apply-the-changes).

## If a switch is greyed out

A word beside the state tells you why:

| Word                  | Meaning                                                          |
| --------------------- | ---------------------------------------------------------------- |
| **Starts on demand**  | The service starts when another one needs it. It has no switch.  |
| **Masked**            | The service is blocked. Choose **Unmask** first.                 |
| **Masked at runtime** | Another program blocks the service, usually until the next boot. |
| **Temporary**         | A program made the service. It is gone after a restart.          |

Point at any other word in the row to read what it means.

## If the list stays empty

If the message says that the services could not be read, click **Read Again**.
Inside a container, there may be no systemd to ask.

## See also

- [Components](components.md)
- [The Console](console.md)
- In the ArchWiki: [systemd](https://wiki.archlinux.org/title/Systemd),
  [systemd/User](https://wiki.archlinux.org/title/Systemd/User),
  [Journal](https://wiki.archlinux.org/title/Systemd/Journal)
