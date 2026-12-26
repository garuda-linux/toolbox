# Users and Groups

**Users and Groups** adds and removes accounts, sets passwords and changes what
each account may do.

![The Users and Groups page with its account list](images/users.png)

The list shows the accounts of people. To see the accounts of the system as
well, turn off **Regular Users Only**. **You** marks your own account.

**Edit…** and the menu with the three dots at the right of a row hold everything
you can change.

## Add a user

1. Click **Add User…**.
2. Enter the **Full name**. A **User name** is suggested, which you can change.
3. Enter the password twice.
4. Tick **Administrator** if the user may install software and change the
   system.
5. Click **Add User Now** and enter your own password.

![The dialog that adds a user, with the user name taken from the full name](images/users-add.png)

The user is added at once and can log in right away. If it did not work, the
dialog opens again with your entries. **Show Console** shows the reason.

**More Options** holds settings that most users do not need, such as another
[login shell](https://wiki.archlinux.org/title/Command-line_shell) or another
place for the home folder.

> [!NOTE]
> A user name may contain lowercase letters, digits, `-` and `_`. It cannot
> start with a digit.

## Set a password

1. Open the menu of the user and click **Set Password…**.
2. Enter the new password twice.
3. Click **Set Password Now** and enter your own password.

A password with fewer than eight characters is accepted, but the dialog warns
that it is short.

The new password works at once. It is never saved in the queue or shown in the
Console.

## Make a user an administrator

1. Open the menu of the user and click **Groups…**.
2. Tick `wheel`.
3. Click **Queue Changes** and [apply your changes](applying.md).

![The groups of a user, with a tick beside each group the user is in](images/users-groups.png)

> [!WARNING]
> An administrator can change everything on the computer, including the files
> and passwords of other users.

The other [groups](https://wiki.archlinux.org/title/Users_and_groups) in the
list give access to single features, for example `docker`. The change takes
effect the next time the user logs in.

## Change the name or the shell

1. Click **Edit…** on the user.
2. Change the **Full name** or the **Login shell**.
3. Click **Queue Changes** and [apply your changes](applying.md).

## Move the home folder

1. Make sure that the user is logged out.
2. Click **Edit…** on the user and enter the new path in **Home folder**. It
   must be below `/home` or `/srv`.
3. Turn on **Move the files to the new folder** to take the files along. The new
   folder must not exist yet.
4. Click **Queue Changes** and [apply your changes](applying.md).

If a power loss stops the move, apply the change again. A finished move is
skipped. If both folders are still there, or only the old one, the step fails
and its message in the Console says what to do. No file is touched then.

> [!WARNING]
> If you leave **Move the files to the new folder** off, the user starts with
> the new folder and does not see the old files. The files stay in the old
> folder. To undo the change, enter the old path again.

You cannot move your own home folder, since you are logged in.

## Lock an account

Open the menu of the user and click **Lock**, then [apply your
changes](applying.md). The user can no longer log in with the password.
**Unlock** allows it again, with the same password.

> [!NOTE]
> A locked user can still log in with an [SSH
> key](https://wiki.archlinux.org/title/SSH_keys), if one is set up.

## Remove a user

1. Open the menu of the user and click **Remove…**.
2. Tick **Also delete the home folder** if you no longer need the files.
3. Click **Queue Removal** and [apply your changes](applying.md).

Until you apply, **Don't Remove** takes it back.

> [!WARNING]
> If you delete the home folder, all files of the user are lost. This cannot be
> undone.

## Add or remove a group

The **Groups** tab lists every group and its members. To see only the groups
people use, keep **Hide System Groups** on. The search looks at names, group IDs
and members.

- To add a group, click **Add Group…**, enter a name and click **Queue Group**.
- To remove a group, click the button at the end of its row and then **Queue
  Removal**.

Then [apply your changes](applying.md). Groups of the system cannot be removed.

## What the page refuses

Some changes would lock you out of your computer. The page refuses them and says
why:

| You cannot                                             | Because                                 |
| ------------------------------------------------------ | --------------------------------------- |
| Remove or lock your own account                        | You are using it.                       |
| Remove or lock the last administrator                  | Nobody could change the system.         |
| Change the root account                                | A mistake there can lock out everybody. |
| Remove or change the accounts and groups of the system | Installed programs need them.           |
| Remove the main group of a user                        | The files of the user belong to it.     |
| Use the home folder of another user                    | Both users would share every file.      |

If it says **Lock: state not known**, the app was not allowed to read which
accounts are locked. Click **Read Again** and enter your password.

If the app cannot tell which account you are logged in with, it does not remove
or lock an account, take away administrator rights or change a home folder, as
that could be your own account. This happens with accounts from a server, such
as LDAP.

## See also

- [Components](components.md), which adds your account to groups such as
  `docker`
- [System Tweaks](system-settings.md), which changes your own login shell
- In the ArchWiki: [Users and
  groups](https://wiki.archlinux.org/title/Users_and_groups),
  [sudo](https://wiki.archlinux.org/title/Sudo)
