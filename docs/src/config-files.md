# Config Files

**Config Files** lists the most common configuration files of your system and
your apps, and opens them in an editor. Only files that exist on your system are
shown.

![The Config Files page with its file list](images/configs.png)

> [!TIP]
> Not sure what a setting does? **Open Wiki Page** in the **⋮** menu of a file
> opens its page in the ArchWiki.

## Edit a file

1. Find the file, for example by typing `grub` in the search field. Some rows
   are folders. **Show the Files** lists what is in them.
2. Click **Edit**. The file opens in a text editor in the [Console](console.md).
3. Change the file, save it and quit the editor. In
   [micro](https://wiki.archlinux.org/title/Micro), the editor of Garuda Linux,
   press `Ctrl+s` and then `Ctrl+q`. The Console shows the keys of your editor.
4. A dialog shows what you have changed, with added lines in green and removed
   lines in red.
5. Click **Save**.

![The question before saving, with the changed line in red and green](images/configs-review.png)

A file with a lock beside its name belongs to the system. Saving it asks for
your password.

> [!WARNING]
> A mistake in a system file can keep the computer from starting, for example in
> `/etc/fstab`. Check the changes in the dialog before you save.

If you are not sure, click **Discard…** to drop your changes. If you close the
dialog with the ×, your changes are kept and **Review Changes** opens them
again.

If you prefer a graphical editor, choose **Open in App** in the **⋮** menu. This
works for the files in your home folder.

## Undo a change

The previous version is kept each time you save. The page shows where it is.

| File                     | Previous version                                                           |
| ------------------------ | -------------------------------------------------------------------------- |
| System file              | `/var/lib/garuda-toolbox/backups/`, followed by the path of the file       |
| File in your home folder | `~/.local/state/garuda-toolbox/backups/`, followed by the path of the file |

To restore a system file, copy the previous version back in a terminal, for
example:

```console
$ sudo cp /var/lib/garuda-toolbox/backups/etc/fstab /etc/fstab
```

> [!NOTE]
> Only the last version is kept. The next time you save the file, it is
> replaced.

## Use another editor

The app uses the editor set in the [environment
variable](https://wiki.archlinux.org/title/Environment_variables) `VISUAL` or
`EDITOR`. The editor has to run in a terminal, such as micro, nano, vim or
helix. If none is set, micro, nano or vi is used.

## View a protected file

Some files decide who may administer the system, such as `/etc/sudoers` and
`/etc/passwd`. They have a **View** button instead of **Edit**, because a
mistake there can lock you out of your computer.

- To change accounts and groups, use [Users and Groups](users.md).
- To change `/etc/sudoers`, run `sudo visudo` in a terminal. See
  [sudo](https://wiki.archlinux.org/title/Sudo) in the ArchWiki.

## If a file cannot be edited or saved

| Message                                            | What to do                                                                               |
| -------------------------------------------------- | ---------------------------------------------------------------------------------------- |
| `Not edited here: …`                               | The file is a link to a file that a program manages. Change the setting in that program. |
| The file was changed by another program            | Click **Compare Again**, check the changes and save.                                     |
| `No terminal editor is installed`                  | Install micro on [Packages](packages.md).                                                |
| `Another task runs in the Console`                 | Wait until it has finished.                                                              |
| `… is not a text file` or `… is larger than 1 MiB` | The app cannot edit this file.                                                           |

If you miss a file, it does not exist on your system or it contains secrets,
such as `/etc/shadow`.

## See also

- [The Console](console.md)
- [Merge configuration files](home.md#merge-configuration-files)
- In the ArchWiki: [fstab](https://wiki.archlinux.org/title/Fstab), [Text
  editors](https://wiki.archlinux.org/title/List_of_applications/Documents#Text_editors),
  [Dotfiles](https://wiki.archlinux.org/title/Dotfiles)
