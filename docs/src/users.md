# Users and Groups

**Users and Groups** lists the accounts and groups of your system and lets you
add users, set passwords, lock accounts, change group memberships and remove
what you no longer need.

Most changes here wait in the queue until you apply them. See
[Review and apply changes](applying.md). A changed row says how many
changes wait, for example **1 change queued**.

Adding a user and setting a password run right away instead, because a
password is never kept in the queue. See
[Passwords are never stored](#passwords-are-never-stored).

![The Users and Groups page with its account list](images/users.png)

## Find a user

The **Users** tab shows one row per account with its user name, full name,
user ID, home folder, login shell and groups. Every row has **Edit…** and
a button with three dots at its right. The dots open the other actions:
**Set Password…**, locking, **Groups…** and **Remove…**. A system account
offers only **Groups…**, as a password or an unlock would open a login to it.
Right-click a row
for the same actions.

With the keyboard, press `Tab` to reach the list and pick a row with the
arrow keys. `Enter` or `Space` opens **Edit…**, and `Space` on an account queued
for removal takes the removal back. The `Menu` key or `Shift+F10` opens
the other actions, and `Tab` moves on to the buttons of the row.

- **Regular Users Only** (on at first) shows the accounts of people: user IDs
  from 1000 to 60000. Click the chip to also see the accounts of the system and
  its services. The line beside it counts both, for example
  `Showing 2 of 56 accounts`.
- **You** marks the account you are logged in with.
- **Locked** marks an account whose password is locked.
- **System** marks an account of the system or of a service: every account
  outside the user IDs 1000 to 60000.
- The search field finds users by user name, user ID, full name, home folder,
  login shell and group, without regard to upper and lower case. The button at
  its end clears it. When nobody matches, the page says so. When **Regular Users
  Only** hides every match, the page names it, and **Show All N Matches** turns
  it off.
- **Sort by** at the right of the search field sorts by **User name**, **User
  ID** (at first), **Full name**, **Home folder** or **Login shell**. Accounts
  with the same value stay in the order of their names, and an empty full name
  or shell comes last.
- **Read Again** (the round arrow at the top of the page, or `F5`) reads the
  accounts and the lock state again. An account or a group that another program
  adds, changes or removes shows by itself, a lock set in a terminal only here.

The lock state is kept in `/etc/shadow`, which only root may read. The app
reads it as root, after your password, and gets nothing but the user names
and whether each is locked, never a password hash. When it cannot be read,
a message above the list says that it does not know which accounts are
locked, and why. **Read Again** asks again. Until then the lock entry
in a row's menu reads **Lock: state not known** and cannot be clicked,
because the app cannot tell whether another administrator could still log
in.

## Add a user

1. Click **Add User…**.
2. Optionally enter a **Full name**. While you type it, the **User name**
   below follows its first word in lowercase, with umlauts and accents
   spelled in plain letters: `Jürgen Groß` proposes `juergen`.
3. Keep the proposed **User name** or type another one. Once you changed it,
   the full name no longer touches it. Emptied, it follows the full name
   again. It starts with a lowercase letter or an underscore and holds only
   lowercase letters, digits, hyphens and underscores, at most 32
   characters. The dialog says under the field what is wrong while you type,
   also when the name is taken. The other fields show their problems the
   same way.
4. Enter the password twice.
5. Tick **Administrator** when the user may install software and change the
   system. This puts the user into the group `wheel`. The box is missing when
   the system has no such group.

   The other fields are optional and wait under **More Options**. Open it to
   change any of them.

6. Optionally pick a **Login shell**. **System default** leaves the choice to
   the system. Only shells listed in `/etc/shells` are offered.
7. Optionally enter a **Home folder** as a full path such as
   `/srv/people/ada`. Left empty, the account gets the usual folder
   `/home/<user name>`. The path lies below `/home` or `/srv`. It cannot
   hold `..`, a colon or a line break, and it cannot be the home folder of
   another account or lie in one.
8. Optionally enter a **User ID**. Left empty, the system picks the next
   free one. An account of a person takes a number from 1000 to 60000, a
   system account one below 1000. A number another account has is refused.
9. Tick **No home folder** for an account that needs no files of its own,
   and **System account** for the account of a service. A system account is
   hidden by **Regular Users Only** and gets no password: the password
   fields of step 4 disappear when you tick it.
10. Tick the other groups the user should be in beside its own one. The
    search field above the list finds a group by name.
11. Click **Add User Now** and enter your own password when asked. The account
    is made right away and does not wait in the queue. While the button is
    greyed out, the text beside it says what it waits for, such as "Enter a
    password."

The page stays open. A message above the list says that the account is
being added, then whether it worked. Two steps run: `useradd` creates the
account, with its home folder unless you ticked **No home folder**, then
`chpasswd` sets the password. When the first step fails, the second does not
run. **Show Console** opens the Console with both steps, for example to read
why one failed. Afterwards the new user appears in the list.

When the account could not be added, for example because you closed the
password question, the dialog opens again with everything you entered except
the two passwords. Enter them again and click **Add User Now** once more,
or **Cancel**.

> **Note:** Adding a user is not offered while changes are being applied.
> Wait until they are done.

## Set a password

1. Click the three dots on the user's row, then **Set Password…**.
2. Enter the new password twice.
3. Click **Set Password Now** and enter your own password when asked.

The page stays open. A message above the list says that the password is
being set, then whether it worked. **Show Console** opens the Console with
the `chpasswd` step, for example to read why it failed. The user logs in
with the new password from then on.

### Passwords are never stored

A password you type goes straight from the dialog to the program that sets it
(`chpasswd`), on that program's input. It is not written to the queue, the saved
queue file, the Console, the log or the command line of any program, and the
dialog empties its fields when it closes. A password cannot be only blanks or
hold a line break or another control character, and is at most 512 bytes long.

## Lock or unlock an account

Open the menu with the three dots on the user's row and click **Queue Lock** or
**Queue Unlock**, then apply the queue. The entry follows the account: a locked
account offers **Queue Unlock**. Click **Don't Lock** or **Don't Unlock** in the
same menu to take it back before that. Your own account and the accounts of
the system have no lock entry.

Locking disables the password (`usermod -L`). The user can no longer log in with
it. Other ways in, such as an SSH key, keep working. Unlocking (`usermod -U`)
brings the old password back.

> **Note:** An account that never had a password cannot be unlocked. Set a
> password instead.

## Change the groups of a user

1. Click **Groups…** in the menu of the user's row (the three dots).
2. Tick the groups the user should be in and clear the others. Each line
   names the group with its group ID and the number of its members. The
   primary group is ticked and cannot be cleared. There is no way to tick
   every group at once, because that would also make the user an
   administrator and give it the groups of the system. The search field
   above the list finds a group by name.
3. Click **Queue Changes**, then apply the queue.

Each change runs `gpasswd -a` or `gpasswd -d`. It takes effect at the user's
next login.

## Change the full name or the login shell

1. Click **Edit…** on the user's row.
2. Change the **Full name** or pick another **Login shell**.
3. Click **Queue Changes**, then apply the queue.

The full name cannot hold a colon, comma, equals sign, quotation mark, line
break or another hidden character, such as one that turns the direction of the
text. Room and phone numbers that the account has beside the name stay as they
are.

What you change in one **Edit…** dialog queues together or not at all. When
one part is refused, **Queue Changes** stays greyed out and the text beside
it says why. The home folder of an account that cannot move it, such as your
own, shows the reason in place of its field.

## Change or move the home folder

1. Click **Edit…** on the user's row.
2. Enter the new path in **Home folder**. It is a full path such as
   `/srv/people/ada` below `/home` or `/srv`, without `..`, a colon or a
   line break, and not the home folder of another account. With the files
   moved, it can neither lie in one nor hold one, and that goes for the
   current home folder of the account too.
3. Decide about the files with **Move the files to the new folder**, which
   shows once the path differs from the current one. The dialog says below
   it what will happen.
4. Click **Queue Changes**, then apply the queue.

| **Move the files to the new folder** | What applying does (`usermod`)                                                                                             |
| ------------------------------------ | -------------------------------------------------------------------------------------------------------------------------- |
| Off (at first)                       | Only the account's entry changes (`-d`). No file is moved. The new folder must exist already                               |
| On                                   | Every file moves from the old folder to the new one (`-d -m`). The new folder must not exist yet, the folder above it must |

> **Warning:** With **Move the files to the new folder** all data of the user
> moves when you apply. On another disk it is copied and then deleted at the old
> place, which can take a long time. Without it the account points at the new
> folder at once. If that folder does not exist, the user has no home folder at
> the next login. To undo either, change the home folder back the same way.

Applying refuses a move without the folder above the new one, without the old
folder, or to another disk without room for the files. **Stop** waits until a
move has ended. When a move fails and the old folder still has every file, the
account gets that folder back and the Console says so. A copy that stays behind
is named there and never deleted. Delete it yourself before you try again.

The user must be logged out when you apply, because `usermod` refuses an
account that still runs programs. For the same reason the home folder of the
account you are logged in with cannot be changed here. Until you apply, the
row shows the queued folder and whether the files move. Entering the current
folder again takes the change back.

## Remove a user

1. Click **Remove…** in the menu of the user's row (the three dots).
2. Read what goes: the account and its password, its own group when nobody
   else is in it, and its group memberships.
3. Tick **Also delete the home folder** when the user's files should go too.
   It is off each time you open the dialog.
4. Click **Queue Removal**, then apply the queue.

Click **Unqueue Removal** on the row to take the removal back before you
apply.

> **Warning:** With **Also delete the home folder** every file in the home
> folder and the user's mail spool are deleted when you apply. This cannot be
> undone. Without it the folder stays on the disk and you can delete or keep
> it yourself.

Only a home folder below `/home` or `/srv` can be deleted. For an account whose
folder lies elsewhere, such as `/opt/app`, the dialog refuses the box and says
why. Leave the box off to remove the account and keep the folder. The same
holds for a folder that is or holds the home folder of another account.

A folder that is a mount of its own, or holds one, is not deleted either,
because the files of the mounted disk would go too. The step then fails, and
the account stays. Unmount it first, or remove the account and keep the folder.

Other changes queued for the user are dropped when you queue its removal,
and no other change of the user is taken while the removal waits.

An account that another program removed before you apply counts as removed:
the change leaves the queue and the Console says so. A home folder that is
still there is named and stays, also with **Also delete the home folder**.
When the window reads the system before you apply, the change leaves the queue
at once and a note says so.
The same holds for a group that is gone and for a member who left it.

A queued change of an account that is gone leaves the queue as well, and so
does putting a user into a group that is gone, unless a queued group or
package may still create it. A note names the change and the reason.

A queued removal remembers the user ID and the home folder. When another account
has the name by the time you apply, or the folder to delete is another one, the
step fails and nothing is deleted. Take the removal back and queue it again to
remove the account as it is now. The removal of a group remembers the group ID
in the same way.

## Add or remove a group

The **Groups** tab lists every group with its group ID and members. Its search
field finds groups by name, group ID and member, and **Sort by** at its right
sorts them by **Group name**, **Group ID** (at first) or **Most members**. A
group that is only queued has no group ID yet and comes last by ID.

To add one, click **Add Group…**, enter a **Group name** (the same rules as
for user names) and click **Queue Group**. The new group shows as **New**
right away, and users can be put into it before you apply.

To remove one, click the button at the end of its row and confirm with **Queue
Removal**. Its members leave it. Files that belong to the group keep its number
as their group. The same button takes a queued group or a queued removal back.
With the keyboard, `Space` on a row presses its button.
System groups and the primary group of a user have no such button, because their
removal would be refused.

## What the page refuses

The page says why above the list or in the dialog. Group cards on the
[Components](components.md) page follow the same rules.

| You try to                                                                                                                                   | Why not                                                          |
| -------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------- |
| Change a root account (user ID 0) in any way                                                                                                 | A mistake there can lock everybody out of the system             |
| Lock or remove the account you are logged in with                                                                                            | You would lose the session you are working in                    |
| Take the last administrator out of `wheel` and `sudo`, or remove it                                                                          | Nobody could administer the system anymore                       |
| Lock the password of the last administrator                                                                                                  | Nobody could log in to administer the system anymore             |
| Lock an administrator while the lock state is unknown                                                                                        | Another administrator may be locked already                      |
| Lock, remove or take out of `sudo` an administrator without `wheel`                                                                          | The app cannot tell who else may administer the system           |
| Change an account that waits for its removal, or put a user into a group that does                                                           | The removal would undo it. Take the removal back first           |
| Remove a system account (shown without the filter)                                                                                           | Installed programs and services run as these accounts            |
| Lock, unlock, give a password or a login shell to, put into `wheel` or `sudo`, or move the home of an account outside user IDs 1000 to 60000 | System accounts and `nobody` (65534) stay as they are            |
| Delete a home folder that is or holds the home folder of another account                                                                     | The other account would lose its files                           |
| Remove a system group (group ID below 1000)                                                                                                  | Installed programs rely on it                                    |
| Remove the primary group of a user                                                                                                           | The user's files and logins need it. Remove the user instead     |
| Clear the primary group in the groups dialog                                                                                                 | An account always has one                                        |
| Pick a shell that `/etc/shells` does not list                                                                                                | Programs such as display managers refuse such accounts           |
| Add a user or group whose name exists already                                                                                                | Names are unique. A new user also gets a group of its own name   |
| Change the home folder of your own account                                                                                                   | `usermod` refuses an account that runs programs                  |
| Give an account the home folder of another one                                                                                               | Two accounts would share every file                              |
| Make a home folder, or move the files, inside the home folder of another person                                                              | The other person could swap the folder before the files arrive   |
| Move the files to a folder that holds the home folder of another account                                                                     | `usermod` moves files only to a folder that does not exist yet   |
| Move the files to a folder inside or around the current home folder of the account                                                           | A folder moves neither into itself nor onto one that exists      |
| Put a home folder outside `/home` and `/srv`                                                                                                 | The user would own files where the system trusts only root       |
| Move the files below a folder everyone may write, such as `/tmp`                                                                             | Another user could swap the folder before the files arrive       |
| Ask for a user ID that is taken or out of range                                                                                              | IDs are unique, and people and services have ranges of their own |

An administrator whose password is locked, or queued to be locked, does not
count as an administrator who remains. With two administrators, only one of
them can be locked, and once one is locked the other is the last
administrator. While the lock state is unknown, removing an administrator or
taking one out of a group counts the administrators by group membership alone.
A queue kept from an earlier session is checked again once the lock state is
known, and a removal or group change in it that would take the last unlocked
administrator is dropped. When such a removal and a lock compete for the last
administrator, the removal is dropped and the lock stays, because a lock is
easy to undo.

While applying, the app checks the root account, system groups, the home
folder path, the user ID and the shell again. At that point, removing a
group fails unless its group ID is between 1000 and 60000. This also keeps
`nobody` (65534).

## See also

- [Review and apply changes](applying.md)
- [The Console](console.md)
- [System Tweaks](system-settings.md), which also sets your own login shell
- [Components](components.md), whose cards add your account to groups such as
  `docker`
- [The command line](cli.md)
