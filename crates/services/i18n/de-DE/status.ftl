# The status bar at the bottom of the window.

status-reading = System wird eingelesen…
status-dry-run = Testmodus: Es wird nichts geändert.
# The first read of the system failed, so the pages that wait for it show
# this with Read again.
status-read-failed = Das System konnte nicht gelesen werden
# $parts lists the parts by their names below, joined by commas.
status-probes-failed = Einige Teile des Systems konnten nicht gelesen werden: { $parts }
# The info button after it. $reasons is one line per part with its error.
status-probes-reasons =
    Gründe:
    { $reasons }

# The parts of the system the app reads.
probe-packages = installierte Pakete
probe-sync-packages = Pakete der Repositorys
probe-package-graph = Paketabhängigkeiten
probe-units = Systemdienste
probe-user-units = Benutzerdienste
probe-masked-units = maskierte Systemdienste
probe-masked-user-units = maskierte Benutzerdienste
probe-accounts = Benutzer und Gruppen
probe-login-shells = Login-Shells
probe-available-shells = verfügbare Shells
probe-dns = DNS-Einstellungen
probe-hblock = Werbeblocker (hBlock)
probe-wifi-backend = WLAN-Backend
probe-garuda-update = Einstellungen von garuda-update
probe-module-blacklist = Blacklist der Kernelmodule
probe-merges = offene .pacnew-Dateien
probe-boot-loader = Bootloader
probe-grub = Bootmenü (GRUB)
probe-kernel-cmdline = Kernel-Befehlszeile (systemd-boot)
probe-plymouth = Splash-Screen (Plymouth)
probe-virtual-machine = Prüfung auf virtuelle Maschine
probe-user-configs = Konfigurationsdateien des Benutzers
probe-linux-packages = Kernelpakete
probe-running-kernel = laufender Kernel
probe-kernel-releases = installierte Kernel
probe-supported-locales = unterstützte Sprachen
probe-enabled-locales = aktivierte Sprachen
probe-system-locale = Systemsprache
probe-user = Benutzerkonto
probe-live-iso = Prüfung auf Live-System
probe-desktops = installierte Desktops
probe-edition = Garuda-Edition
probe-reboot-pending = ausstehender Neustart
# Why a probe failed. The parts that the system printed stay as they are.
probe-cause-command = { $command } wurde { $status } beendet: { $stderr }
probe-cause-exit-code = mit Exitcode { $code }
probe-cause-signal = durch ein Signal
probe-cause-timed-out = { $command } hat nach { $seconds } s nicht geantwortet und wurde abgebrochen
probe-cause-cancelled = { $command }: abgebrochen
probe-cause-too-large = { $command }: die Ausgabe ist zu lang
probe-cause-unreadable-output = die Ausgabe von { $command } ist nicht lesbar: { $line }
probe-cause-what = { $what }: { $error }
probe-cause-not-utf8 = { $what } ist kein UTF-8: { $raw }
probe-cause-user-id = in { $path } steht keine UID
probe-cause-root = in { $path } steht kein Root-Dateisystem
probe-cause-entries = { $path } enthält keine lesbare Zeile
probe-cause-update-ahead = laut { $path } liegt das letzte Update in der Zukunft
probe-cause-boot-time = keine Startzeit in /proc/stat
probe-cause-kernel-release = die Version des Kernels konnte nicht ermittelt werden
probe-cause-not-a-file = { $path } ist keine Datei
probe-cause-nul-in-path = der Pfad { $path } enthält ein NUL-Zeichen
# $names lists the repositories by name, joined by commas.
probe-cause-unread-repositories = die Paketdatenbank fehlt oder ist beschädigt für: { $names }
probe-cause-panicked = die Abfrage ist abgestürzt
# $kind is a kind of name, $reason says why the value breaks its rule.
probe-cause-name = { $kind } `{ $value }` ist ungültig: { $reason }
probe-cause-listing = lsblk hat keine Geräteliste ausgegeben: { $words }
probe-cause-order-line = paru hat eine unvollständige Zeile ausgegeben: { $line }
# The phrase a failed read names, when the source is not a path or a command.
probe-subject-local-database = die lokale Datenbank
probe-subject-disks = die Datenträger
probe-subject-running-kernel = der laufende Kernel
probe-subject-route-list = ip hat keine Routenliste ausgegeben
probe-subject-build-order = die Build-Reihenfolge von { $package }
name-reason-empty = der Wert ist leer
name-reason-too-long = der Wert ist länger als { $max } Zeichen
name-start-package = der Wert muss mit einem Buchstaben, einer Ziffer, `@`, `_` oder `+` beginnen
name-start-unit = der Wert muss mit einem Buchstaben, einer Ziffer, `_` oder `@` beginnen
name-start-account = der Wert muss mit einem Kleinbuchstaben oder `_` beginnen
name-start-locale = der Wert muss mit einem Buchstaben beginnen
name-start-host = der Wert muss mit einem Buchstaben, einer Ziffer oder `:` beginnen
name-start-kernel-parameter = der Wert muss mit einem Buchstaben, einer Ziffer oder einem der Zeichen `_.,:/@+%!~^[]` beginnen
name-start-menu-entry = der Wert darf nicht mit `-` beginnen
name-start-path = der Wert muss mit `/` beginnen
name-start-loader-default = der Wert muss mit einem Buchstaben, einer Ziffer, `@`, `*`, `?` oder `[` beginnen
name-start-build-run = der Wert muss mit einem Kleinbuchstaben oder einer Ziffer beginnen
name-start-letter-or-digit = der Wert muss mit einem Buchstaben oder einer Ziffer beginnen
name-reason-invalid-character = der Wert enthält `{ $character }`
name-reason-unknown-unit-type = am Ende fehlt der Unit-Typ, etwa `.service`
name-reason-invalid-component = der Wert muss ein absoluter Pfad ohne `.` und `..` sein
name-reason-wrong-file-type = der Dateityp passt nicht
name-reason-unknown-device = der Wert ist kein Kernel-Name eines Datenträgers, einer Partition oder eines Device-Mapper-Geräts
name-kind-package = Paketname
name-kind-unit = Unit-Name
name-kind-user = Benutzername
name-kind-group = Gruppenname
name-kind-locale = Locale-Name
name-kind-kernel-module = Kernelmodulname
name-kind-charset = Zeichensatzname
name-kind-dkms-module = DKMS-Modulname
name-kind-dkms-version = DKMS-Modulversion
name-kind-kernel-release = Kernelversion
name-kind-host = Hostname oder Adresse
name-kind-kernel-parameter = Kernel-Parameter
name-kind-plymouth-theme = Name des Plymouth-Themes
name-kind-menu-entry = Bootmenü-Eintrag
name-kind-grub-picture = GRUB-Hintergrundbild
name-kind-grub-theme = GRUB-Theme-Datei
name-kind-disk = Datenträger
name-kind-partition = Partition
name-kind-volume = Partition oder Device-Mapper-Gerät
name-kind-mapper = Device-Mapper-Name
name-kind-bootloader-id = Bootloader-Name
name-kind-loader-entry = systemd-boot-Eintrag
name-kind-loader-default = systemd-boot-Standardeintrag
name-kind-build-run = AUR-Build
