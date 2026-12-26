page-maintenance-subtitle = Updates, Aufräumen, Werkzeuge und Reparaturen.
maintenance-programs-failed = Es konnte nicht ermittelt werden, welche Programme installiert sind.

maintenance-tabs = Wartungsbereiche
maintenance-tab-common = Allgemein
maintenance-tab-reset = Einstellungen zurücksetzen
maintenance-tab-repairs = Reparaturen

maintenance-operations = Paketpflege
maintenance-operations-detail = Aufgaben vormerken, um sie zusammen mit den übrigen Änderungen zu übernehmen, oder eine davon sofort in der Konsole ausführen.
maintenance-run-now = Jetzt ausführen
maintenance-unqueue = Vormerkung entfernen
maintenance-queued = Vorgemerkt: ausführen
maintenance-op-upgrade-system = System aktualisieren
maintenance-op-upgrade-system-detail = Alle Pakete aktualisieren. Ist garuda-update installiert, werden dabei auch Snapshots erstellt und Prüfungen ausgeführt.
maintenance-op-upgrade-system-queue = Update vormerken
maintenance-op-remove-orphans = Verwaiste Pakete entfernen
maintenance-op-remove-orphans-answer = Verwaiste Pakete entfernen
maintenance-op-remove-orphans-detail = Pakete entfernen, die als Abhängigkeiten installiert wurden und nicht mehr gebraucht werden.
maintenance-op-remove-orphans-queue = Entfernen vormerken
maintenance-op-remove-orphans-question = Pakete, die nur als Abhängigkeit installiert wurden und nicht mehr gebraucht werden, werden entfernt. Die Konsole zeigt sie vorher an und fragt noch einmal nach.
maintenance-op-remove-orphans-needless = Es gibt keine verwaisten Pakete.
maintenance-op-clean-package-cache = Paket-Cache leeren
maintenance-op-clean-package-cache-answer = Paket-Cache leeren
maintenance-op-clean-package-cache-detail = Alte Versionen installierter Pakete, nicht mehr installierte Pakete und abgebrochene Downloads aus dem Cache löschen.
maintenance-op-clean-package-cache-queue = Leeren vormerken
maintenance-op-clean-package-cache-question = Alte Versionen installierter Pakete, alle nicht mehr installierten Pakete und abgebrochene Downloads werden aus dem Cache gelöscht. Von jedem installierten Paket bleibt die neueste Version im Cache. Ältere Versionen von Chaotic-AUR- und AUR-Paketen gibt es danach nur noch über einen Snapshot.
maintenance-op-refresh-keyring = Schlüsselbund aktualisieren
maintenance-op-refresh-keyring-detail = Die neuesten Schlüssel herunterladen, mit denen pacman die Pakete der Repositorys auf Echtheit prüft.
maintenance-op-refresh-keyring-queue = Aktualisieren vormerken
maintenance-op-remove-database-lock = pacman-Sperre entfernen
maintenance-op-remove-database-lock-detail = Die Sperre eines abgebrochenen Updates löschen. Solange pacman läuft, bleibt sie erhalten.
maintenance-op-remove-database-lock-needless = Die Datenbank von pacman ist nicht gesperrt.
maintenance-op-aur-upgrade-detail = Die aus dem AUR gebauten Pakete mit paru aktualisieren. Rückfragen erscheinen im Terminal.
maintenance-op-remove-database-lock-queue = Entsperren vormerken

maintenance-tools = Werkzeuge
maintenance-tools-detail = Werkzeuge für Aufgaben, die mehr als einen Klick brauchen.
maintenance-open = Öffnen
maintenance-install-open = Installieren und öffnen…
# The dot beside the title of a tool that is not installed.
maintenance-not-installed = Nicht installiert

maintenance-tool-missing = Die Installation startet sofort in der Konsole und fragt nach dem Passwort. Danach wird das Werkzeug geöffnet.
maintenance-ranker-missing = Dafür wird rate-mirrors benötigt. Die Installation startet sofort in der Konsole und fragt nach dem Passwort. Danach beginnt der Geschwindigkeitstest.
maintenance-ranking = Die Mirrors werden getestet. Das dauert bis zu fünf Minuten. Die Konsole öffnet sich, sobald die neue Liste fertig ist.
maintenance-ranking-progress = Mirrors werden getestet, { $time }
maintenance-ranking-cancel = Test abbrechen
maintenance-tool-arch-mirrors = Arch-Mirrors aktualisieren
maintenance-tool-arch-mirrors-detail = Mit reflector-simple die schnellsten Mirrors von Arch Linux auswählen, also die Server, von denen Pakete heruntergeladen werden.
maintenance-tool-chaotic-mirrors = Chaotic-AUR-Mirrors aktualisieren
maintenance-tool-chaotic-mirrors-detail = Die Mirrors von Chaotic-AUR (fertig gebaute Pakete aus dem Arch User Repository) nach Geschwindigkeit sortieren und die schnellsten speichern.
maintenance-tool-btrfs-assistant = Btrfs Assistant
maintenance-tool-btrfs-assistant-detail = Snapshots verwalten und Btrfs-Dateisysteme warten.
maintenance-tool-edit-repositories = Repositorys bearbeiten
maintenance-tool-edit-repositories-detail = Repositorys mit pace, dem Editor für pacman.conf, aktivieren und deaktivieren.
maintenance-tool-merge-pacdiff = Konfigurationsupdates zusammenführen
maintenance-tool-merge-pacdiff-detail = { "." }pacnew- und .pacsave-Dateien nebeneinander vergleichen und zusammenführen. Sie entstehen, wenn ein Update eine Konfigurationsdatei betrifft, die von Hand geändert wurde.

# Why a tool did not start after its install. $tool is the tool's name,
# $program the path of the missing program.
maintenance-problem-launch-absent = { $tool } wurde nicht gestartet, da { $program } auch nach der Installation fehlt.
maintenance-problem-mirrors-timeout = Der Test der Chaotic-AUR-Mirrors hat länger als fünf Minuten gedauert und wurde abgebrochen. Die Mirrorliste ist unverändert.
maintenance-problem-mirrors-start = Die Chaotic-AUR-Mirrors wurden nicht getestet, da rate-mirrors nicht gestartet werden konnte: { $reason }
maintenance-problem-mirrors-missing = das Programm ist nicht installiert
maintenance-problem-mirrors-panicked = der Test wurde unerwartet beendet
maintenance-problem-mirrors-exit = Der Test der Chaotic-AUR-Mirrors ist fehlgeschlagen, daher ist die Mirrorliste unverändert. Die Internetverbindung prüfen und den Test wiederholen.
maintenance-problem-mirrors-invalid = Der Test hat keine brauchbare Mirrorliste ergeben. Die Liste für Chaotic-AUR ist unverändert.

maintenance-reset = App-Einstellungen
maintenance-reset-detail = Apps auswählen, deren Einstellungen auf den Garuda-Standard zurückgesetzt werden sollen. Die aktuellen Dateien bleiben als Sicherung erhalten.
maintenance-reset-empty = Keine Standardeinstellungen gefunden
maintenance-reset-empty-detail = In /etc/skel liegen keine Standardeinstellungen von Garuda.
# In place of the list, over the reason.
maintenance-reset-unread = Die Standardeinstellungen konnten nicht gelesen werden
maintenance-reset-unread-detail = Der Grund steht in der Logdatei von Garuda Toolbox.
maintenance-reset-button = Auswahl zurücksetzen…
maintenance-reset-busy = Die gewählten Einstellungen werden zurückgesetzt…
maintenance-reset-copied =
    { $count ->
        [one] 1 Datei zurückgesetzt.
       *[other] { $count } Dateien zurückgesetzt.
    }
# $new counts the files the home lacked, so no backup was made of them.
maintenance-reset-copied-new =
    { $count ->
        [one] 1 Datei zurückgesetzt ({ $new } neu).
       *[other] { $count } Dateien zurückgesetzt ({ $new } neu).
    }
# Follows maintenance-reset-copied when a file was replaced.
maintenance-reset-backups = Die alten Dateien wurden mit der Endung .bak und dem Datum gesichert.
maintenance-reset-nothing = Die Einstellungen entsprechen bereits dem Garuda-Standard.
# $names lists the applications, separated by commas.
maintenance-reset-failed = Einige Einstellungen konnten nicht zurückgesetzt werden: { $names }
maintenance-reset-question =
    { $count ->
        [one] 1 Einstellung zurücksetzen?
       *[other] { $count } Einstellungen zurücksetzen?
    }
# $files is the comma list of the home files a reset replaces.
maintenance-reset-replaces = Ersetzt { $files }
# $count is the number of files listed.
maintenance-reset-intro =
    { $count ->
        [one] Diese Datei wird durch die Standardversion von Garuda ersetzt. Die aktuelle bleibt als Sicherung erhalten:
       *[other] Diese Dateien werden durch die Standardversionen von Garuda ersetzt. Die aktuellen bleiben als Sicherung erhalten:
    }
# $count is the number of files listed, all of them new to the home.
maintenance-reset-intro-new =
    { $count ->
        [one] Diese Datei fehlt bisher und wird neu angelegt:
       *[other] Diese Dateien fehlen bisher und werden neu angelegt:
    }
maintenance-reset-looking = Die Dateien werden mit dem Garuda-Standard verglichen…
# $file is a file the home lacks.
maintenance-reset-new = { $file }  (neu)
maintenance-reset-confirm = Zurücksetzen

maintenance-repairs = Reparaturen
maintenance-repairs-detail = Jede Reparatur läuft in der Konsole. Dort erscheinen auch Rückfragen.
# $packages lists the missing packages, separated by commas. $count is
# how many they are.
maintenance-repairs-missing =
    { $count ->
        [one] Für die ausgegrauten Reparaturen muss erst { $packages } installiert werden. Die Installation startet sofort in der Konsole und fragt nach dem Passwort.
       *[other] Für die ausgegrauten Reparaturen müssen erst { $packages } installiert werden. Die Installation startet sofort in der Konsole und fragt nach dem Passwort.
    }
maintenance-install-missing = { $packages } installieren
maintenance-run = Ausführen
# Runs a repair after a question.
maintenance-run-ask = Ausführen…
maintenance-repair-health-check = Systemprüfung
maintenance-repair-health-check-detail = Mit garuda-health nach häufigen Problemen suchen.
maintenance-repair-health-fix = Systemprobleme beheben
maintenance-repair-health-fix-detail = Häufige Probleme, die garuda-health findet, automatisch beheben.
maintenance-repair-remote-fix = Paketverwaltung zurücksetzen
maintenance-repair-remote-fix-answer = Paketverwaltung zurücksetzen
maintenance-repair-remote-fix-detail = pacman.conf, die Mirrorlisten und den Schlüsselbund auf den Garuda-Standard zurücksetzen.
maintenance-repair-remote-keyring = Schlüsselbund zurücksetzen
maintenance-repair-remote-keyring-detail = Den Schlüsselbund von pacman auf den Garuda-Standard zurücksetzen.
maintenance-repair-remote-full-fix = Vollständig zurücksetzen
maintenance-repair-remote-full-fix-answer = Vollständig zurücksetzen
maintenance-repair-remote-full-fix-detail = pacman vollständig zurücksetzen und alle Pakete neu installieren.
maintenance-repair-remote-reset-audio = Audio zurücksetzen
maintenance-repair-remote-reset-audio-answer = Audio zurücksetzen
maintenance-repair-remote-reset-audio-detail = PipeWire neu installieren und die Audiokonfiguration zurücksetzen.
maintenance-repair-remote-reset-snapper = Snapper zurücksetzen
maintenance-repair-remote-reset-snapper-answer = Snapper zurücksetzen
maintenance-repair-remote-reset-snapper-detail = Snapper vollständig zurücksetzen und die Konfigurationen neu anlegen.
maintenance-repair-remote-reinstall = Pakete neu installieren
maintenance-repair-remote-reinstall-answer = Pakete neu installieren
maintenance-repair-remote-reinstall-detail = Alle installierten Pakete neu installieren.

# The question before a repair that reinstalls packages or throws away
# what the user had. $repair is the repair's name, such as Full reset.
maintenance-repair-question = { $repair }?
maintenance-repair-remote-fix-question = Die pacman.conf und die Mirrorlisten werden durch die Standardversionen von Garuda ersetzt. Selbst hinzugefügte Repositorys gehen dabei verloren.
maintenance-repair-remote-full-fix-question = Die pacman.conf wird durch die Standardversion von Garuda ersetzt, und alle installierten Pakete werden neu heruntergeladen und installiert. Das dauert lange und setzt eine funktionierende Internetverbindung voraus.
maintenance-repair-remote-reset-audio-question = PipeWire und WirePlumber werden neu installiert und die Audioeinstellungen auf den Standard zurückgesetzt.
maintenance-repair-remote-reset-snapper-question = Alle Snapper-Snapshots und Backup-Subvolumen werden gelöscht und die Snapper-Konfigurationen neu angelegt. Ältere Snapshots lassen sich danach nicht mehr wiederherstellen.
maintenance-repair-remote-reinstall-question = Alle installierten Pakete werden neu heruntergeladen und installiert. Das dauert lange und setzt eine funktionierende Internetverbindung voraus.
maintenance-repair-needs = Benötigt { $package }
