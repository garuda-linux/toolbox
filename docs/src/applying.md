# Review and apply changes

Most changes wait in a queue until you apply them, so you can collect several
and enter your password once.

![The list of queued changes above the footer, with Remove All… and Apply](images/changes-popover.png)

## Review the queue

A bar at the bottom of the window counts the waiting changes, for example **2
changes queued**. Click **Review** to list them.

- To drop one change, click the × at its end. What came along with the change,
  such as the headers of a kernel, is dropped as well.
- To drop every change, click **Remove All…** and confirm. With a single
  change in the list, the button is called **Remove…**.
- To close the list, click **Hide**.

You can also take back a change on its own page, with **Unqueue**.

> [!NOTE]
> Waiting changes are kept if you quit the app. They are there again the next
> time you open it.

## Apply the changes

1. Click **Apply**, or press `Ctrl+Enter`.
2. If something will be removed, the list opens first. Check it and click
   **Apply** again.
3. Enter your password.

The [Console](console.md) opens and shows every step. If everything worked, it
says **All changes applied** and the queue is empty.

While changes are applied, most pages do not take new changes.

## If a step fails

The steps after the failed one do not run, and the Console says **Not all
changes were applied**.

1. Read the message in the Console. See [A step
   failed](troubleshooting.md#a-step-failed) for common causes.
2. Fix the cause.
3. Click **Apply** again. Only the changes that are left will run.

The list marks what happened to each change that is left:

| Tag                | Meaning                                    |
| ------------------ | ------------------------------------------ |
| **Did not finish** | The change was started, but not completed. |
| **Not run**        | The change was not started.                |

If you close the password dialog, nothing is changed.

> [!NOTE]
> If a change is no longer possible, for example because the account was deleted
> in the meantime, the app takes it out of the queue and tells you why.

## If Apply is greyed out

Point at **Apply** to see what it waits for:

- Another task runs in the Console. Wait until it has finished.
- The app has just started and still checks the saved changes. This takes a
  moment.
- The accounts of the system could not be read, and an account change is queued.
  Click **Read Again**.
- A queued AUR package has no build order yet. See [Apply waits for a build
  order](troubleshooting.md#apply-waits-for-a-build-order).
- `garuda-toolbox queue apply` runs in a terminal. See [The queued changes are
  not shown](troubleshooting.md#the-queued-changes-are-not-shown).

## Use the queue from a terminal

The window and the [command line](cli.md#the-queue) share one queue. If you
change the queue in a terminal, the window shows the change and tells you about
it.

## See also

- [The Console](console.md)
- [Packages from the AUR](packages.md#packages-from-the-aur)
- [Troubleshooting](troubleshooting.md)
