
sidebar-collapse = Collapse sidebar
sidebar-expand = Expand sidebar
sidebar-menu = Menu
sidebar-search = Search

console-title = Console
console-idle = No changes are being applied

# The command palette (Ctrl+K).
palette-search = Search pages, settings, services, apps and packages
palette-no-match = Nothing found
palette-no-match-detail = The palette looks at pages, commands, settings, services, config files, Maintenance operations, apps and packages.
# Labels over the palette's groups of rows. The Maintenance group takes
# the page's name.
palette-group-pages = Pages
palette-group-commands = Commands
palette-group-apps = Apps
palette-group-packages = Packages
palette-group-aur = AUR
# The keys a shortcut in the command palette names, as they are labelled on a keyboard.
key-ctrl = Ctrl
key-enter = Enter
# The last row of a group that shows only its best rows. $count is how many rows the group has, $page the name of the page that lists them all.
palette-show-all = Show All { $count } in { $page }
# The last row of a group that shows only its best rows, which shows the rest right there. $count is how many rows the group has.
palette-show-all-here = Show All { $count }
command-apply = Apply Changes
command-toggle-sidebar = Toggle Sidebar
command-toggle-console = Toggle Console
command-open-palette = Command Palette
command-review-changes = Review Changes
command-quit = Quit
command-focus-search = Search This Page
command-help = Help for This Page
command-report-bug = Report Bug…
command-clear-changes = Clear Queue
command-zoom-in = Zoom In
command-zoom-out = Zoom Out
command-zoom-reset = Reset Zoom

# The global menu, which Plasma shows in the title bar or a panel. The
# titles of its menus.
appmenu-file = File
appmenu-view = View
appmenu-go = Go
appmenu-settings = Settings
appmenu-help = Help
# Opens the Settings page, as Configure does in other KDE apps.
appmenu-configure = Configure Garuda Toolbox…
appmenu-handbook = Garuda Toolbox Handbook
appmenu-about = About Garuda Toolbox
# Opens the list of queued changes, where they are applied. A dialog
# follows, hence the dots.
appmenu-review-and-apply = Review and Apply…
# Asks before it removes every queued change.
appmenu-clear-changes = Clear Queue…
# A check item: the sidebar shows the page names.
appmenu-sidebar-expanded = Expanded Sidebar

# Notes at the top right of the page about background results.
toast-name = Notification
toast-plan-succeeded = Your changes were applied.
toast-plan-failed = A step failed. Open the Console to see what happened.
# The user clicked Stop while packages were installed. $packages are their
# names, comma separated. $command installs them again, such as
# "sudo pacman -S figlet".
toast-install-stopped = The installation was stopped, so the setup of { $packages } may be incomplete. Install again in a terminal to repair that: { $command }
toast-link-failed = The link did not open.
# $cause is the error in English, as the program wrote it.
settings-not-saved = A setting could not be saved: { $cause }
settings-thread-gone = Settings can no longer be saved until Garuda Toolbox is started again. What you change now is lost when it closes.
# $cause is the error in English, as the program wrote it.
toast-queue-not-saved = The queued changes could not be saved, so they are lost when the app closes: { $cause }
# A garuda-toolbox queue command changed the window's queued changes.
toast-queue-edited-outside = The queue was changed from the command line.
# Another window, or a command that did not reach this window, changed the queued changes.
toast-queue-edited-elsewhere = The queue was changed outside this window.
# Several queued changes that belong together left the queue at once.
# $changes are their sentences, as the list of the changes shows them.
toast-taken-back = Taken back: { $changes }
# A queued removal should have deleted the home folder of $user too, but the
# account was removed outside the app before the queue was applied.
toast-user-gone-home-stays = { $user } was removed already. The home folder /home/{ $user } is still there and was not deleted.
toast-user-gone = { $user } was removed already. There is no /home/{ $user } to delete, a home folder elsewhere would still be there.
# A page's rule refuses a queued change by now. $change is the change as the
# list of the changes words it, $why the sentence of that page.
toast-change-rejected = Taken out of the queue: { $change }. { $why }
toast-boot-repair-hidden = Boot Repair is only offered on the live system. To test it here, close this window and start the app with --boot-repair.
# Another start of the app asked for a report.
toast-upload-question-open = An upload question is open, so no new report was collected. Answer it first.
# A program the app started, such as the installer or a Maintenance tool,
# ended with an error. $name is its program name.
toast-tool-failed = { $name } ended with an error. The log file says why.
toast-tool-not-started = { $name } could not be started: { $reason }
# After Copy name in a row menu.
toast-copied = Copied “{ $name }” to the clipboard.

# The names of the window's parts for screen readers.
pane-sidebar = Pages
pane-page = Page
pane-console = Console
pane-changes = Changes to apply
