
status-reading = Reading the system…
status-dry-run = Test mode: nothing is changed.
# The first read of the system failed, so the pages that wait for it show
# this with Read again.
status-read-failed = The system could not be read
# $parts lists the parts by their names below, joined by commas.
status-probes-failed = Some parts of the system could not be read: { $parts }
# The info button after it. $reasons is one line per part with its error.
status-probes-reasons =
    Why they could not be read:
    { $reasons }

probe-packages = installed packages
probe-sync-packages = repository packages
probe-package-graph = package dependencies
probe-units = system services
probe-user-units = user services
probe-masked-units = masked system services
probe-masked-user-units = masked user services
probe-accounts = users and groups
probe-login-shells = login shells
probe-available-shells = available shells
probe-dns = DNS settings
probe-hblock = ad blocking (hBlock)
probe-wifi-backend = Wi-Fi backend
probe-garuda-update = garuda-update settings
probe-module-blacklist = blocked kernel modules
probe-merges = configuration files to merge
probe-boot-loader = boot loader
probe-grub = boot menu (GRUB)
probe-kernel-cmdline = kernel command line (systemd-boot)
probe-plymouth = boot splash (Plymouth)
probe-virtual-machine = virtual machine check
probe-user-configs = your configuration files
probe-linux-packages = kernel packages
probe-running-kernel = running kernel
probe-kernel-releases = installed kernels
probe-supported-locales = supported languages
probe-enabled-locales = enabled languages
probe-system-locale = system language
probe-user = your account
probe-live-iso = live system check
probe-desktops = installed desktops
probe-edition = Garuda edition
probe-reboot-pending = pending restart
# Why a probe failed. The parts that the system printed stay as they are.
probe-cause-command = { $command } ended with { $status }: { $stderr }
probe-cause-exit-code = exit code { $code }
probe-cause-signal = a signal
probe-cause-timed-out = { $command }: no answer within { $seconds } s, stopped
probe-cause-cancelled = { $command }: cancelled
probe-cause-too-large = { $command }: the program printed too much
probe-cause-unreadable-output = { $command } printed something that could not be read: { $line }
probe-cause-what = { $what }: { $error }
probe-cause-not-utf8 = { $what } is not UTF-8: { $raw }
probe-cause-user-id = { $path } names no user id
probe-cause-root = { $path } lists no root
probe-cause-entries = { $path } has no readable line
probe-cause-update-ahead = the last update in { $path } lies in the future
probe-cause-boot-time = no boot time in /proc/stat
probe-cause-kernel-release = the kernel names no release
probe-cause-not-a-file = { $path } is no file
probe-cause-nul-in-path = { $path }: NUL in the path
# $names lists the repositories by name, joined by commas.
probe-cause-unread-repositories = the package database is missing or broken for: { $names }
probe-cause-panicked = the probe panicked
# $kind is a kind of name, $reason says why the value breaks its rule.
probe-cause-name = { $kind } `{ $value }` is invalid: { $reason }
probe-cause-listing = lsblk printed no device list: { $words }
probe-cause-order-line = paru printed an incomplete order line: { $line }
# The phrase a failed read names, when the source is not a path or a command.
probe-subject-local-database = the local database
probe-subject-disks = the disks
probe-subject-running-kernel = the running kernel
probe-subject-route-list = ip printed no route list
probe-subject-build-order = the build order of { $package }
name-reason-empty = it is empty
name-reason-too-long = it is longer than { $max } characters
name-start-package = it must start with a letter, a digit, `@`, `_` or `+`
name-start-unit = it must start with a letter, a digit, `_` or `@`
name-start-account = it must start with a lowercase letter or `_`
name-start-locale = it must start with a letter
name-start-host = it must start with a letter, a digit or `:`
name-start-kernel-parameter = it must start with a letter, a digit or one of `_.,:/@+%!~^[]`
name-start-menu-entry = it must not start with `-`
name-start-path = it must start with `/`
name-start-loader-default = it must start with a letter, a digit, `@`, `*`, `?` or `[`
name-start-build-run = it must start with a lowercase letter or a digit
name-start-letter-or-digit = it must start with a letter or a digit
name-reason-invalid-character = it contains `{ $character }`
name-reason-unknown-unit-type = it needs a unit type suffix such as `.service`
name-reason-invalid-component = it is no absolute path without `.` and `..` parts
name-reason-wrong-file-type = its file type does not fit
name-reason-unknown-device = it is no disk, partition or mapped device as the kernel names them
name-kind-package = package name
name-kind-unit = unit name
name-kind-user = user name
name-kind-group = group name
name-kind-locale = locale name
name-kind-kernel-module = kernel module name
name-kind-charset = character set name
name-kind-dkms-module = DKMS module name
name-kind-dkms-version = DKMS module version
name-kind-kernel-release = kernel release
name-kind-host = host name or address
name-kind-kernel-parameter = kernel parameter
name-kind-plymouth-theme = Plymouth theme name
name-kind-menu-entry = boot menu entry
name-kind-grub-picture = GRUB background picture
name-kind-grub-theme = GRUB theme file
name-kind-disk = disk
name-kind-partition = partition
name-kind-volume = partition or mapped device
name-kind-mapper = device-mapper name
name-kind-bootloader-id = boot loader name
name-kind-loader-entry = systemd-boot entry
name-kind-loader-default = systemd-boot default entry
name-kind-build-run = AUR build run
