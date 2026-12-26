
changes-title = Queued Changes
# The count in the footer bar under the page. $count is how many.
changes-pill =
    { $count ->
        [one] { $count } change queued
       *[other] { $count } changes queued
    }
changes-running =
    { $count ->
        [one] Applying { $count } change
       *[other] Applying { $count } changes
    }
changes-review = Review
changes-show-console = Show
changes-open-console = Show the Console
changes-hide = Hide
changes-together = Applied together, one password
changes-apply-all =
    { $count ->
        [one] Apply the Change
       *[other] Apply { $count } Changes
    }
# The button that drops one change, named after it for screen readers.
changes-remove = Remove “{ $change }”
# Asks first, hence the ellipsis.
changes-remove-all-ask =
    { $count ->
        [one] Remove…
       *[other] Remove All…
    }
changes-remove-all =
    { $count ->
        [one] Remove Change
       *[other] Remove All
    }
changes-remove-all-question =
    { $count ->
        [one] Remove the queued change?
       *[other] Remove all { $count } queued changes?
    }
changes-apply = Apply
# The question before a queue is applied that blocks what the session lives on or turns it off.
changes-ask-title = Change What Your Session Needs?
# The title of the question that removes every queued change.
changes-remove-all-title =
    { $count ->
        [one] Remove the Change
       *[other] Remove All Changes
    }
changes-keep =
    { $count ->
        [one] Keep It
       *[other] Keep Them
    }
# Tag of a change whose last apply stopped before all its steps ended well.
change-unfinished = Did not finish
# Tag of a change whose last apply was cut off, as when the computer lost
# power. Nobody knows how far it came.
change-cut-off = Cut off
# Tag of a change whose last apply stopped before the change was started.
change-not-run = Not run
# Why Apply is disabled. A queue restored from an earlier run waits until
# every page has checked it against the system.
changes-wait-read = Apply waits until the system has been read.
changes-wait-locks = Apply waits for the lock state of the accounts. The Users and Groups page says when it cannot be read.
changes-wait-aur = Apply waits for the package list of the AUR. The Packages page says when it cannot be read.
# Why Apply is disabled while a queued AUR build has no build order yet. $reason
# names the package and why its order is missing.
changes-wait-orders = Apply waits for a build order. { $reason }
# A queued AUR build that no read has answered yet. $name is the package.
changes-wait-order-unknown = { $name } waits for its build order.
# Why Apply is disabled while the build orders of the queued AUR packages are
# read. $names lists the packages.
changes-wait-reading = Apply waits until the build orders of { $names } are read.
# Drops an Apply that waits for the build orders.
changes-cancel-apply = Cancel
changes-wait-running = Apply waits until the changes being applied are done.
# While a test, a log or an editor runs.
changes-wait-other-run = Apply waits until the run in the Console is done.
# Why Apply did not start while garuda-toolbox queue apply runs in a terminal.
changes-wait-command = Apply waits until garuda-toolbox queue apply in the terminal is done.

# The lines under a queued AUR package. $bases are the packages paru builds,
# $count the repository packages it installs as dependencies.
changes-build-reading = Reading the build order
changes-build-waiting = Waits for its build order
changes-build-ready =
    Builds { $bases }. { $count ->
        [one] Installs one repository package as a dependency.
       *[other] Installs { $count } repository packages as dependencies.
    }
changes-build-packages = Packages
changes-old-path-password = paru asks for the password for each step, so it may ask several times.
# Why Apply is disabled after a read failed, for example when the password
# prompt was closed. The popover shows it with a Read again button.
changes-unread-accounts = Apply waits: the accounts of this system could not be read.
changes-unread-locks = Apply waits: the lock state of the accounts could not be read.
changes-unread-aur = Apply waits: the package list of the AUR could not be read.
changes-unread-system = Apply waits: the services or the installed packages could not be read.
# Why a queued change was taken out of the queue, after its sentence.
changes-why-part-unread = This part of the system could not be read.
changes-why-part-missing = This system lacks what the change needs.
changes-why-locale-unwanted = The language { $name } belongs to is no longer enabled.
changes-why-aur-gone = { $name } is no longer in the AUR.
changes-why-unit-alias = { $name } is only another name of a unit. Mask the unit under its own name.
changes-why-unit-gone = The unit file of { $name } is gone.
changes-why-unit-type = The app masks only services, sockets and timers.
changes-why-setting-gone = The app no longer offers this setting, or only in another form. Set it again if you still want it.
changes-why-settings-unread = The app could not read its list of settings, so it cannot check this one. Reinstall garuda-toolbox, then set it again.
# A queued system update after garuda-update was removed.
changes-update-with-pacman = The update now runs with pacman, as garuda-update is no longer installed.

# $name is what the change is about.

change-account-lock = Lock the account { $name }
change-account-unlock = Unlock the account { $name }
change-clean-package-cache = Clean the package cache
change-config-merge-discard = Keep { $file }, delete the saved copy { $copy }
change-config-merge-keep = Keep { $file }, remove { $copy }
change-config-merge-take = Replace { $file } with { $copy }
change-config-merge-write = Merge { $copy } into { $file }
change-dkms-build = Build the { $module } module for kernel { $kernel }
change-dns =
    { $name ->
        [cloudflare] Look up names through Cloudflare
        [google] Look up names through Google
        [quad9] Look up names through Quad9
       *[default] Look up names through the servers of your network
    }
change-driver-allow = Let the driver { $name } load
change-driver-blacklist = Keep the driver { $name } from loading
change-full-name-clear = Remove the full name of { $name }
change-full-name-set = Set the full name of { $user } to { $name }
change-garuda-update-flag-on = Turn on { $name } in Garuda Update
change-garuda-update-flag-off = Turn off { $name } in Garuda Update
change-group-add = Create the group { $name }
change-group-join = Add { $user } to the group { $group }
change-group-leave = Take { $user } out of the group { $group }
change-group-remove = Remove the group { $name }
change-grub-background = Use { $name } as the boot menu background
change-grub-background-none = Remove the boot menu background
change-grub-default = Start { $name } by default
change-grub-default-first = Start the first entry of the boot menu by default
change-grub-default-saved = Start the entry picked last time by default
change-grub-os-prober-on = Look for other systems for the boot menu
change-grub-os-prober-off = Stop looking for other systems for the boot menu
change-grub-parameters-add = Start the kernel also with { $name }
change-grub-parameters-change = Start the kernel also with { $added } and without { $removed }
change-grub-parameters-remove = Start the kernel without { $name }
change-sdboot-parameters-add = Build the kernel images also with { $name }
change-sdboot-parameters-change = Build the kernel images also with { $added } and without { $removed }
change-sdboot-parameters-remove = Build the kernel images without { $name }
change-sdboot-plymouth-theme = Build the kernel images with the boot splash theme { $name }
change-grub-save-default-on = Remember the entry picked in the boot menu
change-grub-save-default-off = Stop remembering the entry picked in the boot menu
change-grub-submenus-on = Put older kernels in a submenu
change-grub-submenus-off = List every kernel in the main boot menu
change-grub-theme = Use the boot menu theme { $name }
change-grub-theme-none = Remove the boot menu theme
change-grub-timeout =
    { $count ->
        [one] Show the boot menu for { $count } second
       *[other] Show the boot menu for { $count } seconds
    }
change-grub-timeout-key = Show the boot menu until a key is pressed
change-grub-timeout-none = Start the default entry without waiting in the boot menu
change-hblock-on = Turn on ad and tracker blocking (hBlock)
change-hblock-off = Turn off ad and tracker blocking (hBlock)
change-home-folder = Move the home folder of { $user } to { $folder }
change-home-folder-entry = Set the home folder of { $user } to { $folder } without moving files
change-loader-timeout =
    { $count ->
        [one] Show the systemd-boot menu for { $count } second
       *[other] Show the systemd-boot menu for { $count } seconds
    }
change-loader-timeout-menu =
    { $name ->
        [menu-force] Show the systemd-boot menu until a key is pressed
       *[other] Hide the systemd-boot menu unless a key is held at start
    }
change-loader-timeout-unset = Use systemd-boot's own menu timeout
change-loader-default = Start { $name } by default with systemd-boot
change-loader-default-saved = Start the entry picked last time by default with systemd-boot
change-loader-default-unset = Start the first entry of the systemd-boot menu by default
change-loader-editor-on = Let anyone edit systemd-boot entries at start
change-loader-editor-off = Stop editing systemd-boot entries at start
change-loader-editor-unset = Use systemd-boot's own setting for editing entries
change-loader-auto-entries-on = Let systemd-boot add the entries it finds
change-loader-auto-entries-off = Stop systemd-boot adding the entries it finds
change-loader-auto-entries-unset = Use systemd-boot's own setting for the entries it finds
change-loader-auto-firmware-on = Add an entry for the firmware setup to systemd-boot
change-loader-auto-firmware-off = Remove the firmware setup entry from systemd-boot
change-loader-auto-firmware-unset = Use systemd-boot's own setting for the firmware entry
change-locale-enable = Add the language { $name }
change-locale-disable = Remove the language { $name }
change-login-shell = Change the login shell of { $user } to { $shell }
change-package-install = Install { $name }
change-package-remove = Remove { $name }
change-aur-install = Build and install { $name } from the AUR
change-plymouth-theme = Use the boot splash theme { $name }
change-refresh-keyring = Refresh the package signing keys
change-remove-database-lock = Remove the package database lock
change-remove-orphans = Remove packages that are no longer needed
change-system-locale = Use { $name } as the system language
change-unit-enable = Start { $name } at boot
change-unit-disable = Stop starting { $name } at boot
change-unit-mask = Keep { $name } from starting at all
change-unit-unmask = Let { $name } start again
change-upgrade-system = Update the system
change-user-config-on = Turn on { $name }
change-user-config-off = Turn off { $name }
change-user-remove-keep-home = Remove the user { $name } and keep the home folder
change-user-remove-with-home = Remove the user { $name } with the home folder
change-user-unit-enable = Start { $name } at login
change-user-unit-disable = Stop starting { $name } at login
change-user-unit-mask = Keep the user service { $name } from starting
change-user-unit-unmask = Let the user service { $name } start again
change-wifi-backend = Run Wi-Fi through { $name }
changes-inhibit-why = Changes are being applied

# The dialog at start when the environment names no home folder, so the
# queued changes have no file. HOME and XDG_STATE_HOME are environment
# variables and stay as they are.
changes-unsaved-title = Queued changes are not saved
changes-unsaved-body = Neither HOME nor XDG_STATE_HOME names an absolute folder, so Garuda Toolbox has no place to save the queued changes. They are lost when the app closes. Set HOME to the home folder and open Garuda Toolbox again.
