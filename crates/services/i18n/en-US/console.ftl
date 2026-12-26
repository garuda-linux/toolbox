# The accessible name of the terminal, as Orca announces it.
console-terminal = Console output
console-leave-hint = Ctrl+Tab leaves the terminal.
console-idle-hint = The output of the next apply shows here.
console-printed-nothing = Nothing was printed.
console-cancel = Stop
console-continue = Build Package
# Above the review buttons, while a build waits for its answer.
console-review-hint = The build files are shown below. Build Package sends y and Enter, so the build goes on. Stop ends the plan.
# $lines is how many lines the Console keeps while build files are reviewed.
console-review-cut = The build files are longer than the { $lines } lines the Console keeps, so their start is gone. The plan was stopped and nothing is built.
console-hide = Hide the Console
console-resize = Resize the Console

console-output-menu = Console output actions
console-copy-output = Copy Output
console-share-output = Share Output…
console-clear-output = Clear Output
console-output-copied = Copied the output to the clipboard.

console-status-running = Applying changes…
# A run that is no queue, such as a system update.
console-status-running-run = Running…
console-status-finished = Finished
# After Stop, until the step that runs has ended.
console-status-stopping = Stopping…
console-status-succeeded = All changes applied
# Steps that found nothing to do, such as a file already as wanted.
console-status-partly =
    { $count ->
        [one] Applied, 1 step had nothing to do
       *[other] Applied, { $count } steps had nothing to do
    }
console-status-nothing = Nothing needed to change
# A dry run: no step ran.
console-status-tested = Test mode: nothing was changed
console-status-failed = Not all changes were applied
# No step ended well. The one that failed may have changed something.
console-status-none-applied = The changes could not be applied
console-status-stopped = Stopped, not all changes were applied

# An edit of a config file. $file is the name of the file.
console-edit-running = Editing { $file }
console-edit-closed = Closed the editor of { $file }
console-edit-cancelled = Canceled the edit of { $file }
console-edit-failed = The editor of { $file } failed

# A run of the Services page. $unit is the name of the unit, as systemd names it.
console-start-running = Starting { $unit }
console-start-done = Started { $unit }
console-start-failed = Could not start { $unit }
console-stop-running = Stopping { $unit }
console-stop-done = Stopped { $unit }
console-stop-failed = Could not stop { $unit }
console-restart-running = Restarting { $unit }
console-restart-done = Restarted { $unit }
console-restart-failed = Could not restart { $unit }
console-reload-running = Reloading { $unit }
console-reload-done = Reloaded { $unit }
console-reload-failed = Could not reload { $unit }
console-logs-running = Reading the log of { $unit }
console-logs-done = The log of { $unit }
console-logs-failed = Could not read the log of { $unit }
console-unit-cancelled = Stopped waiting for { $unit }
# The run was stopped before its step started, as at the password dialog.
console-unit-never-ran = Canceled, nothing was done to { $unit }

# A test, such as ping, that changes nothing.
console-test-running = Running…
console-test-done = Test finished
console-test-failed = Test ended with an error
console-test-stopped = Test stopped

console-busy = Other changes are still being applied, here or in a terminal. Apply these once they are done.
# The window was killed or crashed during a run, the next one says so.
console-cut-off = The last run was cut off, because the window ended before it. The step that ran then could still finish, the steps after it did not run. Queued changes of that run that may be unfinished are still in the queue, marked “Cut off”.
# $unit is the name of the unit, $command what to type, such as systemctl --user daemon-reload.
console-older-unit-file = The unit file of { $unit } changed on disk, and systemd still uses the older one. Run { $command } in a terminal, then restart the service.
console-cancel-waits = The run stops once the password dialog is answered.
console-others-run = Other changes are still being applied. This run starts once they are done.
console-editing = Save and quit the editor to go on.
console-editing-micro = Press Ctrl+S to save and Ctrl+Q to quit the editor.
console-editing-nano = Press Ctrl+S to save and Ctrl+X to quit the editor.
console-editing-vi = Press Esc, type :wq and press Enter to save and quit the editor.
console-editing-emacs = Press Ctrl+X Ctrl+S to save and Ctrl+X Ctrl+C to quit the editor.
console-editing-joe = Press Ctrl+K X to save and quit the editor.
console-editing-mcedit = Press F2 to save and F10 to quit the editor.
# $unit is the unit that failed.
console-unit-log = { $unit } failed. Its log says why.
# The app was updated while its window was open.
console-older-app = Garuda Toolbox was updated while it was open. Restart it to apply your changes. They stay in the queue.
console-restart-app = Restart Garuda Toolbox
# $reason is the helper's own words, shown as they are.
console-rejected = The helper refused the changes: { $reason }

step-waiting = Waiting
step-running = Running
step-succeeded = Done
# The step found nothing to do, such as a file already as wanted.
step-nothing-to-do = Nothing to do
# A dry run runs no step.
step-not-run = Not run (test mode)
step-cancelled = Canceled
# The run stopped before it came to the step.
step-never-ran = Not run
step-failed-exit = Failed (exit code { $code })
step-failed-signal = Failed (signal { $signal })
step-failed-unknown = Failed

# pkexec did not start the helper.
refusal-dismissed = The password dialog was closed. Nothing was changed.
refusal-denied = The password dialog was closed or the password was not accepted. Nothing was changed.
refusal-no-agent = This desktop could not ask for your password. It needs a polkit agent, the program that shows the password dialog.
refusal-helper-missing = The Garuda Toolbox helper is not installed. Reinstall garuda-toolbox.
refusal-broken = pkexec cannot run on this system. Its message is in the log.

# The plan failed outside any step. $detail is the system's words.
helper-missing-secret = A password is missing for step { $detail }.
helper-start = The helper could not be started: { $detail }
helper-pkexec = pkexec cannot run the helper: { $detail }
helper-no-pipes = The helper started without its input and output.
helper-lost = The helper could not be followed: { $detail }
helper-ended = The helper ended before the changes were done: { $detail }
helper-user-steps = The steps run in the app stopped unexpectedly: { $detail }

# Desktop notifications when the window is in the background.
notify-applied = Changes applied
notify-failed = Changes failed
notify-applied-body = Garuda Toolbox finished applying your changes.
notify-failed-body = A step failed. The Console shows what happened.

# An install failed as a mirror no longer has a package file.
console-mirror-missing = A mirror no longer has a file this install needs: the package databases are older than the mirror. A system update brings them up to date.
# The same where the plan also removes packages, or where a build needs the missing file. The changes may come from the queue or not. The button beside it is home-update-now.
console-mirror-missing-queued = A mirror no longer has a file these changes need: the package databases are older than the mirror. A system update brings them up to date. After the update, start these changes again. Changes in the queue are still there.
console-update-and-retry = Update the System and Try Again

# A step that failed or was stopped left the lock file of pacman.
console-database-locked = pacman's database is locked, so no package can be installed or removed. If no package manager runs, remove the lock on Maintenance.
console-open-maintenance = Open Maintenance
