# The Packages page. Package names, descriptions, versions and file
# paths come from pacman's databases as they are.

packages-search = Search packages
packages-loading = Reading the package lists…
packages-unavailable = The packages are not available on this system: the package databases of pacman could not be read.
packages-failed = The package databases could not be read.
# $names lists the repositories by name, joined by commas.
packages-repositories-unread = The package database is missing or broken for: { $names }. Their packages are not listed. “sudo pacman -Syyu” in a terminal downloads it again.

# Packages installed on purpose, without the dependencies that came along.
packages-filter-explicit = Explicit
packages-filter-installed = Installed
packages-filter-updates = Updates
packages-filter-orphans = Orphans
# Dependencies that installed packages only list as optional dependencies.
packages-filter-optional = Optional
packages-filter-all = All

# Closes the details beside the list.
packages-close = Close the Details
packages-none = No packages to show
packages-none-detail = The repositories offer none and none is installed.
packages-updates-loading = Checking for updates…
packages-updates-failed = Updates could not be checked.
packages-no-updates = No pending updates
packages-no-updates-detail = Home checks for updates. Installed packages with a newer version show here.
packages-no-orphans = No orphans
packages-no-orphans-detail = Every package installed as a dependency is still required or listed as optional by another one.
packages-no-optional = No optional-only dependencies
packages-no-optional-detail = No installed dependency is only optional for another package.
packages-nothing-matches-detail = The search looks at the names and descriptions of the packages in the chosen filter.
# A chip picked a list without a match while the list of all packages has some. $filter is the chip's title, such as Installed, $search what the user typed.
packages-nothing-in-filter = No package under { $filter } matches “{ $search }”
packages-nothing-in-filter-detail = Other packages match the search.
packages-only-in-aur = The repositories have no match, but the AUR has.
packages-show-in-aur =
    { $count ->
        [one] Show the Match in the AUR
       *[other] Show { $count } Matches in the AUR
    }

# Why a click queued nothing.
packages-refused-not-offered = { $name } cannot be installed: no configured repository offers it.
packages-refused-unread = { $name } cannot be queued yet: the installed packages are still being read.
packages-refused-running-unknown = { $name } stays: the running kernel does not belong to an installed package, so no kernel can be removed. If you updated or removed that kernel, restart the computer first.
packages-refused-conflicts = { $name } is installed and conflicts with the package you chose. Remove { $name } first.
# $name is two packages, such as "pulseaudio, pipewire-pulse".
packages-refused-needs-conflicting = { $name } conflict with each other. The package you chose needs the first, and the second stays installed.
packages-refused-conflicts-queued = { $name } is queued for install and conflicts with the package you chose. Take { $name } back first.
packages-refused-twice = { $name } is queued already, from the AUR or from a repository. Take that change back first.
packages-refused-needs-leaving = The package you chose needs { $name }, which is queued for removal. Take the removal of { $name } back first.
packages-refused-needed-by = { $name } is queued for install and needs the package you want to remove. Take { $name } back first.
packages-refused-service-queued = { $name } is queued to start at boot and comes from the package you want to remove. Take the change of { $name } back first.
packages-refused-owner-leaving = The service comes from { $name }, which is queued for removal. Take the removal of { $name } back first.
packages-refused-makes-room = { $name } is queued for install and conflicts with the package you want to keep, so the removal of that package stays queued. Take { $name } back first.
# A row button's name for screen readers: $action is the button, such as Install, $name the package.
packages-action-name = { $action } { $name }

packages-install = Install
packages-remove = Remove
# The buttons that open a question.
packages-install-ask = Install…
packages-remove-ask = Remove…
packages-take-back = Unqueue

packages-tag-dependency = Dependency
packages-tag-foreign = Not from a repository
# $first is the installed package that lists this one as an optional dependency.
packages-tag-optional-for = Optional for { $first }
# $first is the first installed package that lists this one as an optional dependency, $more how many others do.
packages-tag-optional-for-more =
    { $more ->
        [one] Optional for { $first } and one more
       *[other] Optional for { $first } and { $more } more
    }
# $names lists every installed package that lists this one as an optional dependency, joined by commas.
packages-tag-optional-for-all = Optional for { $names }
packages-installed = Installed
# In place of a repository's name.
packages-no-repository = no repository
# The database of a repository could not be read, so it may offer the package.
packages-repository-unread = repository not known

# The question before a removal.
packages-remove-title = Remove { $package }?
packages-remove-confirm = Queue Removal
# Installed packages need $package, so it cannot be removed.
packages-remove-needed-title = { $package } Is Still Needed
packages-remove-required =
    { $count ->
        [one] 1 installed package needs it. Remove that one first:
       *[other] { $count } installed packages need it. Remove them first:
    }
packages-remove-alone = No other package is removed with it.
packages-remove-along =
    { $count ->
        [one] 1 package that nothing else needs is removed with it:
       *[other] { $count } packages that nothing else needs are removed with it:
    }
packages-remove-note = Nothing is removed until you apply the queued changes.

# The -name texts are what screen readers say.
packages-back = Packages
packages-back-name = Back to Packages
# $package is the package the page was opened from.
packages-back-to = { $package }
packages-back-to-name = Back to { $package }
# Shows the rest of a list of names.
packages-more = +{ $count } more
packages-more-name = Show { $count } more
packages-libraries =
    { $count ->
        [one] +1 library
       *[other] +{ $count } libraries
    }
packages-libraries-name =
    { $count ->
        [one] Show 1 library
       *[other] Show { $count } libraries
    }
packages-details-loading = Reading the package…
packages-details-failed = The package could not be read.
packages-gone = { $package } is no longer in any package database
packages-gone-detail = It was removed, or a repository dropped it.
packages-value-none = None

packages-info-repository = Repository
packages-info-installed-version = Installed version
packages-info-url = Website
packages-info-licenses = Licenses
packages-info-groups = Groups
packages-info-size = Installed size
packages-info-date = Install date
packages-info-reason = Install reason
packages-info-provides = Provides
packages-info-conflicts = Conflicts with
packages-info-replaces = Replaces
packages-reason-explicit = Installed explicitly
packages-reason-dependency = Installed as a dependency

packages-depends = Depends on
packages-optional = Optional dependencies
packages-required-by = Required by
# The count of installed files follows it, dimmed.
packages-files = Files
packages-copy-list = Copy List
packages-files-copied = The file list was copied to the clipboard.
# What screen readers call the list of files.
packages-files-list = Installed files
packages-files-filter = Filter files
packages-files-filter-clear = Clear the Filter
packages-files-none = No file matches “{ $filter }”.

packages-history = History
packages-history-all = Show All
packages-history-failed = pacman's log could not be read.
packages-history-none = No changes found in the newest part of pacman's log.
packages-history-installed = Installed
packages-history-upgraded = Upgraded
packages-history-downgraded = Downgraded
packages-history-reinstalled = Reinstalled
packages-history-removed = Removed

# The AUR chip, shown while Settings turns the AUR on. Names,
# descriptions and versions come from the AUR's metadata dump.
packages-filter-aur = AUR
packages-aur-off = AUR packages are hidden.
packages-aur-off-settings = Turn them on in Settings
packages-aur-loading = Reading the AUR's package list…
packages-aur-failed = The AUR's package list could not be downloaded. The next try is a day after this one.
packages-aur-waiting = The AUR's package list is not here yet. The last download failed, the next try is a day after it.
# $date is the day the list was downloaded, such as 2025-01-10.
packages-aur-note = List of { $date }. AUR packages are community scripts that are built on your computer.
# After the note when the last download of a newer list failed.
packages-aur-stale = The list could not be updated, so it may be out of date.
packages-tag-aur = AUR
packages-aur-out-of-date = Out of date
packages-aur-builds = Queued: build and install
packages-aur-votes =
    { $count ->
        [one] 1 vote
       *[other] { $count } votes
    }

# The question before an AUR build.
packages-aur-install-title = Build { $package } from the AUR?
packages-aur-install-body = Built from a community script on your computer. paru shows the build script in the Console before it builds.
# The same question on the split path, where the app shows the build files.
packages-aur-install-body-split = Built from a community script on your computer. The Console shows the build files for your review before anything is built or installed.
packages-aur-queue-build = Queue the Build

packages-aur-maintainer = Maintainer
packages-aur-orphaned = Nobody, orphaned
packages-aur-votes-label = Votes
packages-aur-popularity = Popularity
packages-aur-submitted = First submitted
packages-aur-updated = Last updated
packages-aur-out-of-date-since = Out of date since
packages-aur-page = AUR page
packages-aur-make-depends = Make dependencies
