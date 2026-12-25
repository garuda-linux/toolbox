
page-users-subtitle = Add users, set passwords, lock accounts and change groups.
users-tabs = Users and groups tabs
users-tab-users = Users
users-tab-groups = Groups
users-list-separator = { ", " }

users-search = Search users
users-search-hint = Search
users-search-detail = The search looks at user names, user IDs, full names, home folders, shells and groups.
users-add = Add User…
users-regular-only = Regular Users Only
users-regular-only-detail = Hides the accounts of the system and its services.
users-sort = Sort users
users-order-name = User name
users-order-id = User ID
users-order-full-name = Full name
users-order-home = Home folder
users-order-shell = Login shell
# $shown is how many the filter and search let through, $count all accounts.
users-count = Showing { $shown } of { $count } accounts
users-reading = Reading the accounts…
users-unavailable = User accounts are not available
users-unavailable-detail = /etc/passwd and /etc/group could not be read.
# $filter is the name of the picked filter, $search what was typed.
users-nothing-in-filter = No account under { $filter } matches “{ $search }”
users-nothing-in-filter-detail = Other accounts match the search.
users-none-regular = No regular users
users-none-regular-detail = Clear the filter to see the accounts of the system.
users-show-all = Show All Accounts
users-list = Users
users-keys = Arrow keys pick an account. Return edits it, the Menu key opens its other actions.

users-tag-you = You
users-tag-locked = Locked
users-tag-system = System
users-tag-removal = Queued: remove
users-tag-lock = Queued: lock
users-tag-unlock = Queued: unlock
users-tag-queued =
    { $count ->
        [one] Queued: 1 change
       *[other] Queued: { $count } changes
    }
users-detail = User ID { $uid }, home { $home }, shell { $shell }
users-groups-line = Groups: { $groups }
users-not-set = not set
users-edit = Edit…
users-password = Set Password…
# What a screen reader hears for the row button above. $user is the account.
users-edit-named = Edit { $user }…
users-more = More actions for { $user }
users-lock = Lock
users-unlock = Unlock
users-unqueue-lock = Don't Lock
users-unqueue-unlock = Don't Unlock
users-lock-unknown = Lock: state not known
users-groups = Groups…
users-remove = Remove…
users-keep = Don't Remove
users-root = Root accounts are not changed here.

users-locks-loading = Checking which accounts are locked…
users-locks-dismissed = Locked accounts are not marked, because the password dialog was closed.
users-locks-denied = Locked accounts are not marked, because the password was not entered or not accepted.
users-locks-no-agent = Locked accounts are not marked, because this desktop could not ask for your password. It needs a polkit agent, the program that shows the password dialog.
users-locks-helper-missing = Locked accounts are not marked, because a part of Garuda Toolbox is not installed. Reinstall Garuda Toolbox.
users-locks-unknown = Locked accounts are not marked, because their state could not be read.
users-locks-broken = Locked accounts are not marked, because pkexec, the program that asks for your password, cannot run.

users-run-password-running = Setting the password of { $user }…
users-run-password-done = The password of { $user } is set.
users-run-password-failed = The password of { $user } could not be set. The Console shows why.
users-run-new-account-running = Adding the account { $user }…
users-run-new-account-done = The account { $user } is added.
users-run-new-account-failed = The account { $user } could not be added. The Console shows why.

users-refused-root = { $name } is a root account. Garuda Toolbox does not change it.
users-refused-current-user = { $name } is the account you are logged in with. It cannot lock or remove itself.
users-refused-current-user-home = { $name } is the account you are logged in with. Its home folder cannot change while it runs programs.
# An account from LDAP or sssd has no name the app can compare with.
users-refused-own-account-unknown = Garuda Toolbox cannot tell which account you are logged in with, and this change could affect it.
users-refused-system-account = { $name } is a system account. Only accounts of people can be removed.
users-refused-outside-user-range = { $name } has a user ID outside 1000 to 60000, so it stays as it is.
users-refused-last-admin = { $name } is the last administrator. Without one nobody could administer this system.
users-refused-last-admin-lock = { $name } is the last administrator. With a locked password nobody could administer this system.
users-refused-lock-state-unknown = { $name } cannot be locked while it is unknown which admins are locked.
users-refused-primary-group = { $name } is the primary group of a user, so it stays.
users-refused-system-group = { $name } is a system group. Installed programs rely on it.
users-refused-user-exists = A user named { $name } exists already.
users-refused-group-exists = A group named { $name } exists already.
users-refused-unknown-user = There is no user named { $name }.
users-refused-unknown-group = One of the groups does not exist, or is about to be removed.
users-refused-shell-not-listed = This shell is not listed in /etc/shells.
users-refused-shells-unread = /etc/shells could not be read, so whether it lists this shell is not known.
users-refused-uid-invalid = The user ID is a whole number from 1 to 60000.
users-refused-uid-in-use = Another account already has this user ID.
users-refused-uid-out-of-range = Accounts of people take a user ID from 1000 to 60000, system accounts one below 1000.
users-refused-home-taken = Another account already has this home folder.
users-refused-home-inside-another = This folder lies in the home folder of another account.
users-refused-home-around-another = The home folder of another account lies in this folder.
users-refused-home-overlaps-own = The files cannot move to a folder inside or around the current home folder.
users-refused-home-not-deletable = Only a home folder below /home or /srv can be deleted here. Keep the folder of { $name } to remove the account.
users-refused-home-holds-another = Another account lives in the home folder of { $name }, so it cannot be deleted. Keep the folder to remove the account.
users-refused-user-leaving = { $name } is queued for removal, so nothing else changes on the account. Take the removal back first.
users-refused-group-leaving = One of the groups is queued for removal. Take that removal back first.
users-refused-busy = Other changes are still being applied, so nothing was changed for { $name }. Try again once they are done.
users-refused-unavailable = The user accounts of this system could not be read.

users-name-empty = Enter a name.
users-name-too-long = This is too long.
users-name-invalid-start = Names start with a lowercase letter or an underscore.
users-name-invalid-character = Only lowercase letters, digits, hyphens and underscores are allowed.
users-name-invalid = This is not valid.

users-home-empty = Enter a folder.
users-home-too-long = The home folder is too long.
users-home-not-absolute = The home folder is a full path that starts with a slash, such as /home/ada.
users-home-invalid-character = The home folder cannot hold a colon, a line break or another control character.
users-home-outer-blank = The home folder cannot start or end with a blank.
users-home-invalid-component = The home folder cannot hold “..”, a single dot, two slashes in a row or a slash at the end.
users-home-outside-roots = The home folder must lie below /home or /srv.

users-full-name-too-long = The full name is too long.
users-full-name-invalid-character = The full name cannot hold a colon, comma, equals sign, quotation mark, line break or another hidden character.
users-full-name-leading-dash = The full name cannot start with a hyphen.
users-full-name-outer-blank = The full name cannot start or end with a blank.

users-password-empty = Enter a password.
users-password-blank = The password cannot be only blanks.
users-password-too-long = The password is too long.
users-password-control-character = The password cannot hold a line break or another control character.
# Under the field, while the password is taken but short.
users-password-short = This password is short. Eight characters or more are harder to guess.
users-password-unlocks = The account { $user } is locked. A new password unlocks it.
users-password-mismatch = The two passwords differ.

users-add-title = Add a User
users-field-name = User name
users-field-name-hint = Lowercase letters, digits, hyphens and underscores, at most 32 characters.
users-field-full-name = Full name
users-field-full-name-hint = Optional. The user name below follows its first word until you change it.
users-field-shell = Login shell
users-field-shell-hint = Only shells listed in /etc/shells can be chosen.
users-shell-default = System default
users-field-home = Home folder
users-field-home-hint = Optional. A full path. Leave it empty for the usual folder below /home.
users-field-home-edit-hint = A full path such as /home/ada.
users-field-uid = User ID
users-field-uid-hint = Optional. 1000 to 60000 for a person, below 1000 for a system account.
users-no-home = No home folder
users-no-home-detail = The account gets no folder of its own.
users-system = System account
users-system-detail = For a service, not a person: a user ID below 1000, no password, hidden by “Regular Users Only”.
users-field-password = Password
users-field-repeat = Repeat the password
users-admin = Administrator
# $group is the admin group, wheel.
users-admin-detail = May install software and change the system, after entering their own password. This puts the user into the group { $group }.
users-other-groups = Other groups beside the user's own one
users-groups-search = Search groups
users-add-note = The user is created right away. This asks for your own password.
users-add-confirm = Add User Now
users-add-more = More Options
# Beside the grayed out "Add user now": the first thing it waits for.
users-add-why-no-name = Enter a user name.
users-add-why-bad-name = The user name cannot be used. The note under it says why.
users-add-why-no-password = Enter a password.
users-add-why-no-repeat = Repeat the password.
users-add-why-fields = Correct the field marked above.
users-add-why-busy = Waits until the changes being applied are done.

users-edit-title = Edit { $user }
users-move-files = Move the files to the new folder
users-move-yes = Applying this moves every file from { $old } to { $new }. The new folder must not exist yet, and { $user } must be logged out. On another disk this copies everything and can take long.
users-move-no = Only the entry of the account changes and no file is moved: everything stays in { $old }. { $new } must exist already, or { $user } has no home folder at the next login. { $user } must be logged out when you apply this.
users-home-current-user = The home folder of the account you are logged in with cannot change while it runs programs.
users-edit-note = The changes wait in the queue until you apply them.
users-queue-changes = Queue Changes

users-password-title = Set the Password of { $user }
users-password-note = The password is set right away and asks for your own password. A message tells you when it is done. The password is not kept in the queue or in any file of Garuda Toolbox.
users-password-confirm = Set Password Now

users-groups-title = Groups of { $user }
users-groups-note = Changes wait in the queue until you apply them. They take effect at the user's next login.
users-choice-detail = { $group } (group ID { $gid }, members: { $members })
users-choice-primary = { $group } (primary group, group ID { $gid }, members: { $members })
users-choice-new = { $group } (new group)

users-remove-title = Remove the User { $user }?
users-remove-goes = The removal waits in the queue until you apply it. It deletes:
users-remove-account = • The account { $user } and its password
users-remove-group = • The group { $user }, when the user is its only member
users-remove-memberships = • The membership in these groups: { $groups }
users-remove-home-goes = • The home folder { $home } with every file in it, and the mail spool
users-remove-home-stays = The home folder { $home } stays on the disk.
users-remove-delete-home = Also delete the home folder
users-remove-confirm = Queue Removal

groups-search = Search groups
groups-search-hint = Search
groups-search-detail = The search looks at group names, group IDs and members.
groups-add = Add Group…
groups-hide-system = Hide System Groups
groups-hide-system-detail = Hide the groups that belong to installed programs.
groups-nothing-in-filter = No group under { $filter } matches “{ $search }”
groups-nothing-in-filter-detail = Other groups match the search.
groups-none-regular = Every group is a system group
groups-none-regular-detail = Show the system groups to see them.
groups-show-all = Show All Groups
groups-sort = Sort groups
groups-order-name = Group name
groups-order-id = Group ID
groups-order-members = Most members
groups-list = Groups
groups-reading = Reading the groups…
groups-unavailable = Groups are not available
groups-detail = Group ID { $gid }, members: { $members }
groups-detail-empty = Group ID { $gid }, no members
groups-detail-new = Not added yet
groups-tag-new = Queued: add
groups-tag-system = System
groups-tag-removed = Queued: remove
groups-remove = Remove…
# What a screen reader hears for the row button above.
groups-remove-named = Remove { $group }…
groups-unqueue-new = Don't Add
groups-unqueue-new-named = Don't Add { $group }
groups-unqueue-removal = Don't Remove
groups-unqueue-removal-named = Don't Remove { $group }
groups-remove-title = Remove the Group { $group }?
groups-remove-detail = Its members leave it. Files that belong to the group keep its number as their group. The removal waits in the queue until you apply it.
groups-remove-confirm = Queue Removal

groups-add-title = Add a Group
groups-field-name = Group name
groups-add-note = The group waits in the queue until you apply it. Users can be put into it before that.
groups-add-confirm = Queue Group
