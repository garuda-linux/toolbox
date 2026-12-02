# Review and apply changes

Most changes in the app do not happen right away. They wait in a queue, so
you can collect several and apply them together with one password.

![The list of queued changes above the footer, with Remove All… and Apply](images/changes-popover.png)

## See what waits

While changes wait, a footer under every page shows their number, for example
**2 changes queued**, with **Review** and **Apply**. It runs the full width of
the page below its content, so it never covers a control.

**Review** opens the list of queued changes above the footer. Each change is
one line in plain words, for example **Install firefox**. The × at the end
of a line drops that change. **Hide** closes the list again.

While the [Console](console.md) is open, the same count, **Review** and
**Apply** sit at the right of the Console's header instead.

While the window is open, a `garuda-toolbox` command that changes the queue
edits the window's queue and shows the note **The queue was changed from
the command line.** When 64 such commands wait for the window at once, the
next one fails with `the window has too many queue commands waiting`.

## Remove every waiting change

To start over, click **Remove All…** in the list and confirm the question,
for example **Remove all 3 queued changes?**, with **Remove All**. Nothing
is applied, and the pages show the system as it is again. **Keep Them**
keeps the queue.

> **Note:** There is no undo for this. To get the changes back, make them
> again on their pages.

Waiting changes stay when you quit the app. They are there again on the
next start.

When `garuda-toolbox queue apply` runs in a terminal as the app starts, the
app waits for it. Home says so, and **Apply** waits until the run is done.
Once the run ends, the app loads what is left in the queue by itself,
together with the changes you queued meanwhile, and the message on Home goes
away. See
[The queued changes are not shown](troubleshooting.md#the-queued-changes-are-not-shown).

On that start, **Apply** waits until every page has checked the restored
changes against the system. A queued lock, account removal or group
change waits for the lock state of the accounts, a queued AUR build for
the package list of the AUR. The app reads both by itself. While it
waits, **Apply** is greyed out and its tooltip says what it waits for. If
that part cannot be read, remove the change from the list.

A queued AUR build whose build order is not read yet holds **Apply** as
well, with the same tooltip. Take that build out of the list to apply the
rest. See
[Apply waits for a build order](troubleshooting.md#apply-waits-for-a-build-order).

Each AUR build in the list says where its build order stands:

- **Reading the build order** while Garuda Toolbox reads it.
- **Waits for its build order** while no read has answered yet.
- The reason, such as **has no build order yet: paru could not be asked**,
  when the order could not be read. The banner under the list offers
  **Read Again**.
- **Builds ... and installs N repository packages as dependencies** when the
  order is read. Click **Packages** under it to list every package the build
  builds and installs. Nothing is left out. Scroll the list to see them all.
- **This setup uses the old paru path** with the reason, when the setup takes
  paru's own way. Then paru asks for your password for each step.

A build of a package the AUR does not have, or one of whose dependencies
exists nowhere, is taken out of the list. A message names the package.

While the orders are read, **Cancel** beside **Apply** drops the Apply.
Closing the list does the same.

When the queue holds AUR builds, Garuda Toolbox reads their build orders
again before it starts the run. While it reads, **Apply** is greyed out
and its tooltip says so. A build whose order cannot be read stops the run
before anything is built.

## Apply

1. Click **Apply** in the footer, or **Apply 3 Changes** at the end of the
   list.
2. Enter your password when your desktop asks for it.

The [Console](console.md) opens over the page. Its step list shows every
step with its command, and the terminal shows what the programs print.
When everything ran, the Console's header says **All changes applied** and
the applied changes leave the queue. While a run is in progress **Apply**
is greyed out, and changes you queue then wait for the next apply. A step
that found nothing to do, such as a file that already is as wanted, shows
**Nothing to do**, and the header counts those steps.

> **Note:** If a step fails, the steps after it do not run. The header says
> **Stopped before all changes were applied** and the failed step
> shows its exit code. The changes that did not run stay in the queue, so
> **Apply** runs them again once you have fixed the cause.

A change whose steps did not all finish stays in the queue with the tag **Did
not finish**, even when part of it already shows on its page. An example is
a locale whose line in `/etc/locale.gen` was switched on while `locale-gen`
failed. The tag goes away once an apply runs all of the change's steps.
`garuda-toolbox queue apply` keeps such changes the same way.

If you close the password dialog, nothing changes and the Console shows **The
password dialog was closed. Nothing was changed.**

> **Note:** The app never sees or stores your password. The desktop asks for
> it and remembers the approval itself for a few minutes, so applying again
> right away asks no second time.

## See also

- [The Console](console.md)
- [Maintenance](maintenance.md)
- [Troubleshooting](troubleshooting.md): when a password or a step fails
