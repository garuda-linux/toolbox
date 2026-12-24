# Why a setup builds an AUR package through paru's own way. $reason is one
# of the aur-route texts below.
aur-old-path = This setup uses the old paru path: { $reason }

aur-route-no-account = the account has no entry in /etc/passwd, as with systemd-homed or LDAP accounts
aur-route-system-account = the account is a system account (user id below 1000), and the helper builds only for people
aur-route-linked = the home folder or ~/.cache is a link, or a folder the build needs is missing
aur-route-shared = a folder the build uses can be written by other users
aur-route-through-sudo = the command line asks for the password through sudo, but Garuda Toolbox builds packages itself only with polkit
aur-route-other = the build folder cannot be checked

# Why a queued AUR build has no build order yet. $name is the package.
aur-order-unread = { $name } has no build order yet: paru could not be asked.
aur-order-route = { $name } has no build order: its build folder cannot be used.
aur-order-missing = { $name } has no build order: it or a package it needs is not in the AUR.
aur-order-not-named = { $name } has no build order: paru does not build it from the AUR.
# A queued AUR build left the queue. $name is the package.
aur-dropped = { $name } was taken out of the queue: it or a package it needs is not in the AUR.
