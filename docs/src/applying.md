# Review and apply changes

Most changes in the app do not happen right away. They wait in a queue, so
you can collect several and apply them together with one password.

![The list of queued changes above the footer, with Remove All… and Apply](images/changes-popover.png)

## See what waits

While changes wait, a footer under the page shows their number, for example
**2 changes queued**, with **Review** and **Apply**. It runs the full width of
the page below its content, so it never covers a control. Only the
[Setup Assistant](setup-assistant.md) has no footer.

**Review** opens the list of queued changes above the footer. Each change is
one line in plain words, for example **Install firefox**. The × at the end
of a line drops that change. **Hide** closes the list again.

What came along with a change leaves with it: the 32-bit library of a
package, the services and groups that need it, the headers of a kernel, the
members of a new group, or the removal of PipeWire that switching to
PulseAudio brought. The same holds for **Unqueue** on every page. A note at
the bottom names what left, for example **Taken back: Remove
pipewire-support, Install pulseaudio-support**. A partner that another
queued change still needs stays. The queue does not know which of the
partners you queued by yourself before, so those leave too.

While the [Console](console.md) is open, the same count, **Review** and
**Apply** sit at the right of the Console's header instead.

While the window is open, a `garuda-toolbox` command that changes the queue
edits the window's queue and shows the note **The queue was changed from
the command line.** When 64 such commands wait for the window at once, the
next one fails with `the window has too many queue commands waiting`.
`garuda-toolbox queue show` also makes the window read the system again, so
both leave out the changes that are done by now. While the window runs
something in its Console, `queue add` and `queue remove` are refused with
`the window is still running something, so its queue takes no change`. Run them
again once it is done.

A second window, or a command in another session such as a login over SSH,
cannot reach the open window and writes the saved queue itself. No change of
either side is lost: the window adds what it finds to its own queue, takes
out what was taken back there, and shows the note **The queue was changed
outside this window.** It looks when it comes to the front, when you queue
something and when you click **Apply**. An Apply that finds such a change
stops, so you see the new list before it runs. For the same item, the other
side's change wins.

## Remove every waiting change

To start over, click **Remove All…** in the list and confirm the question,
for example **Remove all 3 queued changes?**, with **Remove All**. Nothing
is applied, and the pages show the system as it is again. **Keep Them**
keeps the queue. With one change queued, the question reads **Remove the
Change** and its answers **Remove Change** and **Keep It**.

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

When the queue removes something, **Apply** in the footer, `Ctrl+Enter` and
**Apply Changes** in the command palette open the list first. **Apply** in
the list, or `Ctrl+Enter` while it shows, runs the queue.

The [Console](console.md) opens over the page. Its step list shows every
step with its command, and the terminal shows what the programs print.
When everything ran, the Console's header says **All changes applied** and
the applied changes leave the queue. A step that found nothing to do, such as
a file that already is as wanted, shows **Nothing to do**, and the header
counts those steps.

While a run is in progress **Apply** is greyed out. Most pages take no changes
until it ends, and say **Changes are being applied. This waits until they are
done.** at the top, or name the test, log or editor that runs instead. Changes
to users and groups can still be queued. They wait for the next apply.

> **Note:** If a step fails, the steps after it do not run. The header says
> **Not all changes were applied** and the failed step
> shows its exit code. The changes that did not run stay in the queue, so
> **Apply** runs them again once you have fixed the cause.

When the queue removes some packages and installs others from the
repositories, everything it installs is downloaded first (`pacman -Sw`). If
the download fails or you stop it, no package is removed and all of these
changes stay in the queue. Free enough space for the download before you
apply: what the removal would free does not count yet.

A change whose steps did not all finish stays in the queue with the tag **Did
not finish**, even when part of it already shows on its page. An example is
a locale whose line in `/etc/locale.gen` was switched on while `locale-gen`
failed. The tag goes away once an apply runs all of the change's steps.
`garuda-toolbox queue apply` keeps such changes the same way.

A package is the exception. `pacman` lists a package as installed before its
install script has run. When you stop a run at that point, the package leaves
the queue although its setup was cut off. A note then names the packages of
the stopped step. See
[Stop a running program](console.md#stop-a-running-program).

Services are switched on and off one by one in their step. When one of them
fails, as its file is gone or it does not start, the others still get their
change. Each service whose switch changed leaves the queue, the others stay.

A queued change can become impossible, for example when its account was
deleted in a terminal, or when the saved queue asks to remove a protected
package. The app takes it out of the queue, and a note names the change and
the reason: **Taken out of the queue: Remove pacman. pacman stays installed.
Needed to install and update software.**

A change the run stopped before shows **Not run** instead: nothing of it was
started. That tag lasts until you close the window.

If the window itself is killed or crashes during a run, the running step can
still finish and the steps after it do not run. At the next start the Console
opens and says that the last run was cut off. Changes that did not run are
still queued.

If you close the password dialog, nothing changes and the Console shows **The
password dialog was closed. Nothing was changed.**

> **Note:** The app never sees or stores your password. The desktop asks for
> it, and it asks at every **Apply**, also right after the last one.

## See also

- [The Console](console.md)
- [Maintenance](maintenance.md)
- [Troubleshooting](troubleshooting.md): when a password or a step fails
