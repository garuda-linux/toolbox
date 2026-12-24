# The Console

The **Console** shows the programs the app runs, as a full terminal. You can
type into it, so programs that ask a question or open an editor work there,
for example the diff review of AUR packages.

Open it with `Ctrl+j` or with **Toggle Console** in the command palette. The
app also opens it when you apply changes or run an operation with **Run
Now**.

![The Console after an apply, with the step list above the terminal](images/console-applied.png)

While nothing has run yet, the terminal says in grey that the output of
the next apply shows there. The line disappears as soon as a program prints.
After a run that printed nothing, it says **Nothing was printed.**

The Console slides up over the page and takes three quarters of its
height. The page keeps its size and stays usable above it, and you can
scroll every row of the page above the Console. Drag the bar at the
Console's top edge to make it taller or shorter. Drag it all the way down,
press `Esc` or click the close button to hide it. `Esc` stays with the
program while you type in the terminal. Behind the Console the page shows
blurred. After a finished run, opening another page hides the Console.

## See how an apply goes

While changes are applied, the line above the terminal says **Applying
changes…** and the step list marks the running step. Each step says **Waiting**,
**Running**, **Done**, **Nothing to do**, **Canceled** or **Failed** with its
exit code. A step the run stopped before says **Not run**.

While you edit a [configuration file](config-files.md), the line names the file
instead, such as **Editing pacman.conf**, and the queued changes stay queued. A
[service](services.md) you start, stop or restart at once is named the same
way, such as **Restarting cups.service**. For a test that changes nothing, such
as ping, the line says **Running…**, and at its end **Test finished**, **Test
stopped** or **Test ended with an error**.

## See how an apply ended

When the apply ends, the line above the terminal says how it went:

- **All changes applied**.
- **Applied, 2 steps had nothing to do** when some steps found their part
  already done, for example a file already as wanted or no orphans to remove.
  **Nothing needed to change** when no step had work.
- **Test mode: nothing was changed** in test mode, where no step runs. Every
  step then says **Not run (test mode)**.
- **Not all changes were applied** when a step failed or the password
  was refused. Changes that did not run stay in the queue, so **Apply** runs
  them again.
- **Stopped, not all changes were applied** when you clicked **Stop**. Changes
  that did not run stay in the queue here too.

After a full system update [Home](home.md) offers **Restart…**, as parts of
the old versions may still run.

### When the helper fails

The helper is the part of the app that runs the steps that need root. When
it fails, a red message in the Console says what failed, with the reason
the system gave:

| Message                                              | What happened                                                                                    |
| ---------------------------------------------------- | ------------------------------------------------------------------------------------------------ |
| **A password is missing for step …**                 | The step needs a password, such as a new user's, and came without one. The helper did not start. |
| **The helper could not be started: …**               | The system did not start the helper, for example because `pkexec` is missing.                    |
| **pkexec cannot run the helper: …**                  | `pkexec` itself is broken on this system, for example not set up as a root program.              |
| **The helper started without its input and output.** | The helper started, but the app could not talk to it.                                            |
| **The helper could not be followed: …**              | The app lost track of the helper while it ran.                                                   |
| **The helper ended before the changes were done: …** | The helper ended early, for example because it was killed.                                       |
| **The steps run in the app stopped unexpectedly: …** | The steps that run with your account, such as AUR updates with `paru`, stopped.                  |

Read the reason in the message, then apply again. If it fails again, see
[A step failed](troubleshooting.md#a-step-failed) and share the output on the
[issue tracker](https://gitlab.com/garuda-linux/applications/toolbox/-/issues).

## Answer a program

Click the terminal, then type. The editor of a
[configuration file](config-files.md) takes the keys without a click. Every key
goes to the running program, including `Tab`, `Ctrl+c` and `Ctrl+v`. These keys
stay with the app:

| Key                          | Does                                          |
| ---------------------------- | --------------------------------------------- |
| `Ctrl+Shift+c`               | Copies the selected output                    |
| `Ctrl+Shift+v`               | Pastes the clipboard into the running program |
| `Ctrl+1` to `Ctrl+9`         | Opens a page of the sidebar                   |
| `Ctrl+Tab`, `Ctrl+Shift+Tab` | Leaves the terminal, forward or back          |

The header of the Console names `Ctrl+Tab` while the terminal has the focus.
Select output by dragging the mouse over it. `Ctrl+Shift+c` also copies from a
run that has ended.

## Answer a review of an AUR build

Before an AUR package is built, the Console shows its build files and waits.
A line above the header says so, with **Build Package** at its end. Read
the files, then do one of these:

- Click **Build Package**, or type `y` and press Enter in the terminal. The
  build goes on.
- Click **Stop**, or press any other key and Enter. The run stops, and
  nothing is built.

Enter alone never continues. **Build Package** is not the default button,
so pressing Enter while the terminal has the focus does not click it.

## Stop a running program

Click **Stop** beside the status line of the Console. It shows only
while something runs. The status line then says **Stopping…** until the run
ends. The running step stops and the steps after it do not run.

A service that is starting, stopping or restarting is the exception:
systemd does that work, and **Stop** only ends the wait for it. The
terminal then says `systemctl stopped waiting, systemd may still carry out
the job`, and the service may still change. [Services](services.md) shows
where it stands.

A home folder that moves with its files is another exception. The move runs to
its end, and **Stop** keeps only the steps after it from running.

So is a package that replaces another one. Once the old package is being
removed, **Stop** waits for the install of the new one, since a stop between
them would leave you with neither.

When you stop any other step that installs packages, a note names them: **The
installation was stopped, so the setup of figlet may be incomplete. Install
again in a terminal to repair that: sudo pacman -S figlet**. `pacman` can
list a package as installed although its install script was cut off. The
pages then show it as installed, so run the command of the note. For a
package from the AUR it is `paru -S figlet`. A package that still shows as
not installed stays in the queue, and **Apply** installs it.

> **Warning:** Stopping a package update in the middle can leave the
> system half updated. Run the update again afterwards.

## Read, copy or clear the output

Scroll the output with the mouse wheel. Once nothing runs, the keyboard
does it too: press `Tab` until a line shows along the bottom of the
terminal, then use the arrow keys, `Page Up`, `Page Down`, `Home` and
`End`.

Once changes ran, the Console's header has a **⋮** button (**Console output
actions** for screen readers). Its menu holds:

- **Copy Output** copies everything the programs printed, as plain text.
  A short note at the top right confirms it.
- **Share Output…** uploads it, see below.
- **Clear Output** empties the terminal and the step list, and the Console
  says **No changes are being applied** again. It also hides the link of an
  earlier upload.

Copy and Share are greyed out while no program printed anything, as after
a test run. Clear is greyed out while changes are applied, because the
running program still draws in the terminal.

Links that a program prints cannot be clicked, and nothing a program prints
opens your browser. Select the address and copy it.

## Share the output

To show the output to someone who helps you, upload it:

1. Open the **⋮** menu and click **Share Output…**.
2. The dialog shows the exact text that will be sent, with your user name, host
   name, home folder and public addresses replaced as on
   [Diagnostics](diagnostics.md#what-the-upload-replaces). Read it and search it
   for anything else you do not want to share. Output that a program prints
   while the dialog is open does not change it.
3. Click **Upload**. One row in the Console says **Uploaded.** and shows
   the link, with **Copy Link** and **Dismiss**. Its **⋮** menu holds **Open in Browser**, **Copy Delete
   Link** and **Delete Now…**.

The upload works like the one on [Diagnostics](diagnostics.md#share-a-report):
the text goes to `bin.garudalinux.org`, encrypted on your computer, and the
server deletes it after one month. Nothing is sent before you click **Upload**.
**Cancel** sends nothing. With **Copy reports to the clipboard** on in Settings,
the link goes to the clipboard by itself.

> **Note:** Anyone who has the link can read the output. Programs print
> names, paths and package lists, so read the text before you upload it.

When the upload fails, a red message in the Console says why, with the same
words as on [Diagnostics](diagnostics.md#when-the-upload-fails). Check your
internet connection and share again.

## See also

- [Review and apply changes](applying.md)
- [Maintenance](maintenance.md)
- [Diagnostics](diagnostics.md)
