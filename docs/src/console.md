# The Console

The **Console** shows what happens while changes are applied. It is a full
terminal, so you can also answer a program that asks a question.

It opens by itself when you apply changes. To open or close it, press `Ctrl+j`.
Drag its top edge to change its height.

![The Console after an apply, with the step list above the terminal](images/console-applied.png)

## Check how an apply went

The line above the terminal shows the result:

| Message                                   | Meaning                                                            |
| ----------------------------------------- | ------------------------------------------------------------------ |
| **All changes applied**                   | Everything worked.                                                 |
| **Applied, 2 steps had nothing to do**    | Everything worked. Some parts were already as you wanted them.     |
| **Not all changes were applied**          | A step failed. The changes that are left stay in the queue.        |
| **The changes could not be applied**      | No step finished. The changes stay in the queue.                   |
| **Stopped, not all changes were applied** | You clicked **Stop**. The changes that are left stay in the queue. |
| **Test mode: nothing was changed**        | The app runs in test mode.                                         |

If a service failed to start, **Show Logs** opens its log.

If a step failed, read the last lines of the output. See [A step
failed](troubleshooting.md#a-step-failed). If the message does not help you, ask
on the [issue
tracker](https://gitlab.com/garuda-linux/applications/toolbox/-/issues) and
share the output.

## Answer a program

Click the terminal and type. All keys go to the program, except these:

| Key                  | What it does                |
| -------------------- | --------------------------- |
| `Ctrl+Shift+c`       | Copies the selected text    |
| `Ctrl+Shift+v`       | Pastes into the terminal    |
| `Ctrl+1` to `Ctrl+9` | Opens a page of the sidebar |
| `Ctrl+Tab`           | Leaves the terminal         |

## Answer a review of an AUR build

Before a package from the
[AUR](https://wiki.archlinux.org/title/Arch_User_Repository) is built, the
Console shows its build files and waits.

1. Read the files. Look for commands or download addresses that have nothing to
   do with the package.
2. Click **Build Package** to continue, or **Stop** to cancel. If you cancel,
   nothing is changed.

See [PKGBUILD](https://wiki.archlinux.org/title/PKGBUILD) in the ArchWiki for
what the parts of a build file mean.

## Stop a running program

Click **Stop**. The running step ends and the steps after it do not run.

Some steps do not stop at once, because the system would be left in a broken
state:

- A package that replaces another one is installed completely.
- A home folder that is being moved is moved completely.
- A service that is starting or stopping may still finish.

> [!WARNING]
> If you stop an update, the system can be left half updated. Run the update
> again before you restart the computer.

If you stop an installation, a note names the affected packages. Run the command
in the note to repair them.

## Copy or share the output

Open the **⋮** menu in the header of the Console:

- **Copy Output** copies everything as plain text.
- **Share Output…** uploads it, so that you can send a link to someone who helps
  you.
- **Clear Output** empties the Console.

**Share Output…** shows the text first. Your user name, host name and addresses
are replaced, see [What the upload
replaces](diagnostics.md#what-the-upload-replaces). Read the text and click
**Upload**. The link shows in the Console and works for one month.

> [!NOTE]
> Anyone who has the link can read the output.

To remove the upload earlier, choose **Delete Now…** in the **⋮** menu beside
the link. If the upload fails, see [When the upload
fails](diagnostics.md#when-the-upload-fails).

## See also

- [Review and apply changes](applying.md)
- [Diagnostics](diagnostics.md)
- [Troubleshooting](troubleshooting.md)
