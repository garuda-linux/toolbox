# Words shared by every part of the app.

# The app's name in title bars and the About page.
app-name = Garuda Toolbox

# The language's own name, shown in the language picker.
language-name = English (United States)

# The ✕ in a search field and the button that empties a list's search.
search-clear = Clear Search

# The title of a list that the search emptied, with the search as typed.
search-nothing-matches = Nothing matches “{ $search }”

# The button under a list whose picked filter hides every match of the search.
# $count is how many match with the filter off.
search-show-all-matches =
    { $count ->
        [one] Show the Match
       *[other] Show All { $count } Matches
    }

# The ✕ in a dialog's title bar.
dialog-close = Close

# The eye in a password field while its text shows as dots.
password-show = Show Password
# The eye in a password field while its text shows.
password-hide = Hide Password

# Asked when the window is closed while changes are being applied.
close-running-question = Quit While Changes Are Being Applied?
close-running-detail = Quitting cancels the run. A step that is halfway done, such as a package update, may leave the system in a broken state.
close-running-keep = Keep Running
close-running-quit = Cancel and Quit

# Asked when the window is closed while Config Files shows an edit that was not applied, or while the merge dialog holds an edited text. $files are the edited files, with commas between them.
close-edit-question = Quit Without Applying Your Edit?
close-edit-detail = Your edits to { $files } are not applied yet. Quitting discards them.
close-edit-keep = Keep Editing
close-edit-quit = Discard and Quit

# The banner of a page whose switches and menus wait while a plan runs.
common-plan-running = Changes are being applied. You can go on once they are done.
# The same banner while a test such as ping runs.
common-test-running = A test is running. You can go on once it is done.
# The same banner while the log of a service is read.
common-log-running = A log is being read. You can go on once it is done.
# The same banner while only the editor of a configuration file runs.
common-editor-open = A configuration file is open in the editor. You can go on once you close the editor.

# The button in a page's header, and the action of a banner that tells of a
# failed read.
common-read-again = Read Again
# The name of a Read again button while a read runs.
common-reading = Reading
# The button that closes a banner.
common-dismiss = Dismiss
# The answer that closes a question and changes nothing.
common-cancel = Cancel
# Closes a dialog in place of Cancel once something was queued from it.
common-done = Done
# The note after a row's text was copied.
common-copied = Copied to the clipboard.
# A button that copies a row's value. $label is the row's label, such as Version.
common-copy-value = Copy { $label }
# The button of a banner whose run has its output in the Console.
common-show-console = Show Console
# The tag of a row with a queued change.
common-changes-with-apply = Queued: change
common-installs-with-apply = Queued: install
common-removes-with-apply = Queued: remove
# A click ran nothing, as other changes are being applied.
common-busy-not-run = Other changes are still being applied, so this did not run. Try again once they are done.
# The same for a longer run, such as an update or a repair.
common-busy-not-started = Other changes are still being applied, so this did not start. Start it again once they are done.

# The actions a row's menu may hold on any page.
row-open-website = Open Website
row-copy-name = Copy Name
row-show-logs = Show Logs
# The menu of a row without a ⋮ button, opened by a right click.
row-menu = Actions for { $name }
# The ⋮ button at a row's right with the actions behind its visible one.
row-more = More actions for { $name }
# The caption left of a sort dropdown.
common-sort-by = Sort by

# Why the protected list keeps an installed package, shown on its row.
protected-boot = Needed to start the system
protected-root = Needed for administrator rights
protected-login = Needed to log in
protected-network = Needed for the network connection
protected-package-manager = Needed to install and update software
protected-desktop = Needed by the desktop
# $name is the package, $why one of the reasons above.
protected-refused = { $name } stays installed. { $why }.
# $name is a dependency the removal would take along, $why one of the
# reasons above.
protected-along = This removal would also take { $name }, which stays installed. { $why }.
# The button that closes the missing-catalog window.
missing-catalog-quit = Quit
# The missing-catalog window: a title, what to do, then the missing folder and the reinstall command, each with a copy button.
missing-catalog-title = Garuda Toolbox Is Not Installed Completely
missing-catalog-body = A folder it needs is missing. Reinstall the garuda-toolbox package, then start the app again.
missing-catalog-folder = Missing folder
missing-catalog-reinstall = Reinstall with
# Shown after Quit was confirmed during a run, until the canceled run ends and the window closes.
close-stopping-title = Stopping the Run

# The mark between a number and its decimals.
number-decimal-mark = .
# A size. $value is the number, already with the decimal mark.
size-b = { $value } B
size-kib = { $value } KiB
size-mib = { $value } MiB
size-gib = { $value } GiB
size-tib = { $value } TiB
size-pib = { $value } PiB
# What screen readers call a button that many rows have: $action is its text, such as Edit, $row the name of its row.
common-action-in-row = { $action }, { $row }
