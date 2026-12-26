page-services-subtitle = Start, stop and enable the system's services and your own.
services-system = System
services-user = User
services-scope = Services to show
services-search = Search services
# Chips: one is picked, each shows what it names.
services-show-running = Running
services-show-enabled = Enabled
# Units that could start at boot but do not. A static unit has no such switch.
services-show-disabled = Disabled
# Units that cannot start at all.
services-show-masked = Masked
# Units that are stopped and did not fail, systemd's "inactive (dead)".
services-show-dead = Inactive
services-show-failed = Failed
services-show-all = All
services-sort = Sort services
services-sort-name = Name
services-sort-state = Problems first
services-reading = Reading the services…
services-none = No service matches.
services-unavailable = systemd is not reachable.
services-denied = You are not allowed to read the services.
services-failed = The services could not be read.
services-user-unavailable = Your user's systemd is not reachable.
services-user-denied = You are not allowed to read your user's services.
services-user-failed = Your user's services could not be read.
services-none-detail = Change the search or the filters to see more services.
services-nothing-in-filter = No service under { $filter }
services-nothing-in-filter-detail = Other services match the search.
services-not-listed = { $name } is no longer in the list of services, so nothing was queued.
# Why an action of a unit's menu cannot be picked, shown on hover.
services-why-busy = Waits until the changes being applied are done.
services-why-masked = A masked unit cannot start. Unmask it first.
services-why-masked-at-boot = A masked unit cannot be enabled. Unmask it first.
services-why-masked-at-runtime = A program or systemd itself masked this unit at runtime. Unmask cannot lift that.
services-why-not-running = Only a running unit can reload its configuration.
services-why-no-reload = This unit cannot reload its configuration. Restart it instead.
services-why-running = The unit runs already.
services-why-stopped = The unit is not running.
services-why-own-file = systemd cannot mask this unit: its own unit file lies where the mask would go. Disable it instead, or remove the file.
services-why-starts-with-apply = This unit is queued to be enabled, which a masked unit cannot be. Turn its switch back first.
services-at-boot = At boot
# The same switch for the units of an account, which start with its session.
services-at-login = At login
# $unit is a unit name such as sshd.service.
services-start-at-boot = Start { $unit } at boot
# $unit is a unit name such as syncthing.service.
services-start-at-login = Start { $unit } at login

# $name is the unit's name, such as sshd.service.
services-actions = Actions for { $name }
services-now = Now
services-with-apply = With Apply
services-start = Start
services-stop = Stop
services-restart = Restart
services-reload = Reload
services-mask = Mask
services-unmask = Unmask
services-disable = Disable

services-enables = Queued: enable
services-disables = Queued: disable
services-masks = Queued: mask
services-unmasks = Queued: unmask

# The unit's state. A detail in brackets says what it does right now.
services-active-active = Running
services-active-failed = Failed
services-active-activating = Starting
services-active-deactivating = Stopping
services-active-reloading = Reloading
services-active-inactive = Stopped
services-active-maintenance = Cleaning up
services-active-refreshing = Refreshing
services-active-other = Unknown state
services-finished = Active (finished)
services-state-detail = { $state } ({ $detail })
services-sub-running = running
services-sub-exited = exited
services-sub-listening = waiting for a connection
services-sub-waiting = waiting for an event
services-sub-active = active
services-sub-mounted = mounted
services-sub-plugged = plugged
services-sub-elapsed = elapsed
services-sub-abandoned = abandoned
services-sub-failed = failed
services-sub-cleaning = cleaning up
services-sub-dead = not running
services-sub-starting = starting
services-sub-stopping = stopping
services-sub-reloading = reloading
services-sub-restarting = restarting

services-file-static = Starts on demand
services-file-masked = Masked
services-file-masked-runtime = Masked at runtime
services-file-indirect = Indirect
services-file-generated = Generated
services-file-linked = Linked
services-file-alias = Alias
services-file-transient = Temporary
services-file-bad = Unreadable file
services-file-unknown = File state unknown
services-file-other = Other file state
services-file-static-hint = Cannot be enabled. It starts when another service or the system needs it.
services-file-masked-hint = Blocked: it cannot be started at all, not even by another service.
services-file-masked-runtime-hint = Blocked until a restart or until the program that did it takes it back. Unmask cannot lift it.
services-file-indirect-hint = Starts through another service or a timer, not by itself.
services-file-generated-hint = Made by systemd from another file, for example /etc/fstab or an autostart entry.
services-file-linked-hint = Its file lies outside the service folders and is linked in.
services-file-alias-hint = Another name of a service listed under its own name.
services-file-transient-hint = Made by a program while it runs. It is gone after a restart.
services-file-bad-hint = systemd could not read its file.
services-file-unknown-hint = No file was listed for this service.
services-file-other-hint = systemd reports a file state this app does not know yet.
services-ask-title = { $verb } { $unit }?
# $unit names one service or several, $count is how many.
services-ask-why =
    { $count ->
        [one] Your session needs { $unit }. Without it, your open programs can close or the network connection can drop.
       *[other] Your session needs { $unit }. Without them, your open programs can close or the network connection can drop.
    }
