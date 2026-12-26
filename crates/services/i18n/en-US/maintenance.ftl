
page-maintenance-subtitle = Keep the system in a good state: updates, cleanups, tools and repairs.
maintenance-programs-failed = The list of installed programs could not be read.

maintenance-tabs = Maintenance tabs
maintenance-tab-common = Common
maintenance-tab-reset = Reset Settings
maintenance-tab-repairs = Repairs

maintenance-operations = Package Care
maintenance-operations-detail = Queue these to apply them with your other changes, or run one now in the Console.
maintenance-run-now = Run Now
maintenance-unqueue = Remove from Queue
maintenance-queued = Queued: run
maintenance-op-upgrade-system = Update system
maintenance-op-upgrade-system-detail = Update every package, with snapshots and checks when garuda-update is installed.
maintenance-op-upgrade-system-queue = Queue Update
maintenance-op-remove-orphans = Remove orphans
maintenance-op-remove-orphans-answer = Remove Orphans
maintenance-op-remove-orphans-detail = Remove packages that were installed as dependencies and are no longer needed.
maintenance-op-remove-orphans-queue = Queue Removal
maintenance-op-remove-orphans-question = Packages that were installed for others and are no longer needed get removed. The Console lists them and asks once more before anything goes.
# Why its Run Now button rests.
maintenance-op-remove-orphans-needless = No package is an orphan.
maintenance-op-clean-package-cache = Clean package cache
maintenance-op-clean-package-cache-answer = Clean Package Cache
maintenance-op-clean-package-cache-detail = Delete old versions of installed packages, packages that are no longer installed and interrupted downloads from the cache.
maintenance-op-clean-package-cache-queue = Queue Cleanup
maintenance-op-clean-package-cache-question = Old versions of installed packages, all packages that are no longer installed and interrupted downloads are deleted from the cache. The newest cached version of each installed package stays. Older versions of Chaotic-AUR and AUR packages can then only come back from a snapshot.
maintenance-op-refresh-keyring = Refresh keyring
maintenance-op-refresh-keyring-detail = Download the newest keys that prove the packages of the repositories are genuine (the keyring).
maintenance-op-refresh-keyring-queue = Queue Refresh
maintenance-op-remove-database-lock = Remove the pacman lock
maintenance-op-remove-database-lock-detail = Delete a lock left behind by an interrupted update. Nothing happens while pacman runs.
# Why its Run Now button rests.
maintenance-op-remove-database-lock-needless = pacman's database is not locked.
maintenance-op-aur-upgrade-detail = Update the packages built from the AUR with paru, which asks its questions in the terminal.
maintenance-op-remove-database-lock-queue = Queue Unlock

maintenance-tools = Tools
maintenance-tools-detail = Programs for tasks that need more than one click.
maintenance-open = Open
maintenance-install-open = Install and Open…
# The dot beside the title of a tool that is not installed.
maintenance-not-installed = Not installed

maintenance-tool-missing = Installing it starts at once in the Console and asks for your password, then the tool opens.
maintenance-ranker-missing = Needs rate-mirrors. Installing it starts at once in the Console and asks for your password, then the ranking starts.
maintenance-ranking = Testing the mirrors. This takes up to five minutes. The Console opens when the new list is ready.
maintenance-ranking-progress = Ranking mirrors, { $time }
maintenance-ranking-cancel = Stop Ranking
maintenance-tool-arch-mirrors = Refresh Arch mirrors
maintenance-tool-arch-mirrors-detail = Choose the fastest Arch Linux mirrors, the servers packages download from, with reflector-simple.
maintenance-tool-chaotic-mirrors = Refresh Chaotic-AUR mirrors
maintenance-tool-chaotic-mirrors-detail = Rank the mirrors of Chaotic-AUR (prebuilt packages from the Arch User Repository) by speed and save the fastest.
maintenance-tool-btrfs-assistant = Btrfs Assistant
maintenance-tool-btrfs-assistant-detail = Manage snapshots and run Btrfs maintenance.
maintenance-tool-edit-repositories = Edit repositories
maintenance-tool-edit-repositories-detail = Turn package repositories on or off with pace, the editor for pacman.conf.
maintenance-tool-merge-pacdiff = Merge configuration updates
maintenance-tool-merge-pacdiff-detail = Compare and merge .pacnew and .pacsave files side by side. An update leaves them beside a configuration file you changed, with its own new version.

# Why a tool did not start after its install. $tool is the tool's name,
# $program the path of the missing program.
maintenance-problem-launch-absent = The install ended, but { $program } is not there, so { $tool } did not start.
maintenance-problem-mirrors-timeout = Ranking the Chaotic-AUR mirrors took longer than five minutes and was stopped. The list of mirrors is unchanged.
maintenance-problem-mirrors-start = The ranking program rate-mirrors could not be started, so the Chaotic-AUR mirrors were not ranked: { $reason }
maintenance-problem-mirrors-missing = the program is not installed
maintenance-problem-mirrors-panicked = the ranking stopped unexpectedly
maintenance-problem-mirrors-exit = Ranking the Chaotic-AUR mirrors failed, so their list is unchanged. Check your internet connection and try again.
maintenance-problem-mirrors-invalid = Ranking gave no usable list of mirrors. The Chaotic-AUR list is unchanged.

maintenance-reset = Application Settings
maintenance-reset-detail = Choose the applications whose settings go back to Garuda's defaults. Your current files are kept as backups.
maintenance-reset-empty = No default settings found
maintenance-reset-empty-detail = This system has no Garuda defaults in /etc/skel.
# In place of the list, over the reason.
maintenance-reset-unread = The default settings could not be read
maintenance-reset-unread-detail = The log of Garuda Toolbox has the reason.
maintenance-reset-button = Reset Selected…
maintenance-reset-busy = Resetting the chosen settings…
maintenance-reset-copied =
    { $count ->
        [one] Reset 1 file.
       *[other] Reset { $count } files.
    }
# $new counts the files the home lacked, so no backup was made of them.
maintenance-reset-copied-new =
    { $count ->
        [one] Reset 1 file ({ $new } new).
       *[other] Reset { $count } files ({ $new } new).
    }
# Follows maintenance-reset-copied when a file was replaced.
maintenance-reset-backups = The old files end in .bak and the date.
maintenance-reset-nothing = Nothing to reset: the settings are Garuda's defaults already.
# $names lists the applications, separated by commas.
maintenance-reset-failed = Some settings could not be reset: { $names }
maintenance-reset-question =
    { $count ->
        [one] Reset 1 Setting?
       *[other] Reset { $count } Settings?
    }
# $files is the comma list of the home files a reset replaces.
maintenance-reset-replaces = Replaces { $files }
# $count is the number of files listed.
maintenance-reset-intro =
    { $count ->
        [one] This file is replaced by Garuda's default. The current one is kept as a backup:
       *[other] These files are replaced by Garuda's defaults. The current ones are kept as backups:
    }
# $count is the number of files listed, all of them new to the home.
maintenance-reset-intro-new =
    { $count ->
        [one] This file is copied from Garuda's defaults:
       *[other] These files are copied from Garuda's defaults:
    }
maintenance-reset-looking = Comparing the files with Garuda's defaults…
# $file is a file the home lacks.
maintenance-reset-new = { $file }  (new)
maintenance-reset-confirm = Reset

maintenance-repairs = Repairs
maintenance-repairs-detail = Each repair runs in the Console, where it can ask its questions.
# $packages lists the missing packages, separated by commas. $count is
# how many they are.
maintenance-repairs-missing =
    { $count ->
        [one] The grayed out repairs below need { $packages }, which is not installed. Installing it unlocks them. It starts at once in the Console and asks for your password.
       *[other] The grayed out repairs below need { $packages }, which are not installed. Installing them unlocks the repairs. It starts at once in the Console and asks for your password.
    }
maintenance-install-missing = Install { $packages }
maintenance-run = Run
# Runs a repair after a question.
maintenance-run-ask = Run…
maintenance-repair-health-check = System health check
maintenance-repair-health-check-detail = Look for common problems with garuda-health.
maintenance-repair-health-fix = Repair system health
maintenance-repair-health-fix-detail = Let garuda-health fix the common problems it finds.
maintenance-repair-remote-fix = Reset package manager settings
maintenance-repair-remote-fix-answer = Reset Package Manager Settings
maintenance-repair-remote-fix-detail = Reset pacman.conf, the mirror lists and the keyring to Garuda's defaults.
maintenance-repair-remote-keyring = Reset keyring
maintenance-repair-remote-keyring-detail = Reset the package signing keys to Garuda's defaults.
maintenance-repair-remote-full-fix = Full reset
maintenance-repair-remote-full-fix-answer = Full Reset
maintenance-repair-remote-full-fix-detail = Reset pacman fully and reinstall every package.
maintenance-repair-remote-reset-audio = Reset audio
maintenance-repair-remote-reset-audio-answer = Reset Audio
maintenance-repair-remote-reset-audio-detail = Reset the sound: reinstall PipeWire and restore its default configuration.
maintenance-repair-remote-reset-snapper = Reset Snapper
maintenance-repair-remote-reset-snapper-answer = Reset Snapper
maintenance-repair-remote-reset-snapper-detail = Reset Snapper fully and create its configurations again.
maintenance-repair-remote-reinstall = Reinstall packages
maintenance-repair-remote-reinstall-answer = Reinstall Packages
maintenance-repair-remote-reinstall-detail = Reinstall every installed package.

# The question before a repair that reinstalls packages or throws away
# what the user had. $repair is the repair's name, such as Full reset.
maintenance-repair-question = { $repair }?
maintenance-repair-remote-fix-question = Your pacman.conf and mirror lists are replaced by Garuda's defaults. Repositories you added are gone afterwards.
maintenance-repair-remote-full-fix-question = Your pacman.conf is replaced by Garuda's default and every installed package is downloaded and installed again. This takes long and needs a working connection.
maintenance-repair-remote-reset-audio-question = PipeWire and WirePlumber are installed again and your audio settings go back to their defaults.
maintenance-repair-remote-reset-snapper-question = Every Snapper snapshot and backup subvolume is deleted and Snapper's configurations are made again. You cannot go back to an older snapshot afterwards.
maintenance-repair-remote-reinstall-question = Every installed package is downloaded and installed again. This takes long and needs a working connection.
maintenance-repair-needs = Needs { $package }
