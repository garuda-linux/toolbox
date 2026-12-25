# The reports themselves stay in English.

page-diagnostics-subtitle = Systemberichte für Forenbeiträge und Fehlermeldungen.

diagnostics-reports = Berichte
# Unfolds the report rows while a report shows.
diagnostics-another = Weiteren Bericht erstellen
diagnostics-collect = Erstellen
# What screen readers call a row's Collect. $name is the report's name.
diagnostics-collect-name = Bericht erstellen: { $name }
# On hover over Collect while the report shown is being uploaded.
diagnostics-collect-waits = Erst nach dem Hochladen wieder möglich.
diagnostics-cancel = Abbrechen

diagnostics-inxi = Systeminformationen
diagnostics-inxi-description = Übersicht über Hardware, Treiber und System, erstellt mit garuda-inxi.
diagnostics-garuda-health = Systemzustand
diagnostics-garuda-health-description = Probleme, die garuda-health am System findet.
diagnostics-systemd-analyze = Startzeit
diagnostics-systemd-analyze-description = Startdauer der einzelnen Dienste und worauf der Systemstart gewartet hat, ermittelt mit systemd-analyze.
diagnostics-journalctl = Journal
diagnostics-journalctl-description = Die letzten 1000 Zeilen des Systemjournals. Fragt nach dem Passwort, falls das eigene Konto keinen Lesezugriff hat.
diagnostics-pacman = pacman-Log
diagnostics-pacman-description = Die Einträge des letzten pacman-Vorgangs.
diagnostics-dmesg = Kernel-Log
diagnostics-dmesg-description = Kernelmeldungen aus dmesg. Fragt nach dem Passwort, falls normale Benutzer sie nicht lesen dürfen.
diagnostics-all = Vollständiger Bericht
diagnostics-all-description = Alle oben genannten Angaben in einem Bericht. Dabei wird eventuell zweimal nach dem Passwort gefragt.

diagnostics-idle-detail = Der Bericht bleibt auf diesem Computer, solange er nicht geteilt wird.
diagnostics-collecting = „{ $name }“ wird erstellt…
# $step counts from 1.
diagnostics-collecting-step = „{ $name }“ wird erstellt ({ $step } von { $count })…
diagnostics-collecting-detail = Wird ein anderer Bericht gestartet, wird dieser abgebrochen.
diagnostics-empty = Für „{ $name }“ gab es keine Ausgabe.
diagnostics-unavailable = „{ $name }“ ist auf diesem System nicht verfügbar.
diagnostics-unavailable-detail = Das nötige Programm ist nicht installiert.
# In place of the text above for the pacman log, which needs a file and no program.
diagnostics-unavailable-log = /var/log/pacman.log fehlt.
diagnostics-dismissed = „{ $name }“ wurde nicht erstellt, da die Passwortabfrage geschlossen wurde.
diagnostics-denied = „{ $name }“ wurde nicht erstellt, da dem Konto die Leseberechtigung fehlt.
diagnostics-no-agent = „{ $name }“ wurde nicht erstellt, weil dieser Desktop nicht nach dem Passwort fragen konnte. Dazu braucht er einen polkit-Agenten, das Programm für die Passwortabfrage.
diagnostics-helper-missing = „{ $name }“ wurde nicht erstellt, da das Hilfsprogramm von Garuda Toolbox fehlt. Garuda Toolbox neu installieren.
# $reason is the program's own words.
diagnostics-failed = „{ $name }“ konnte nicht erstellt werden: { $reason }
# The reasons of a failed collection. The words of a program stay as it printed them.
diagnostics-failed-no-program = Es wurde kein Programm ausgeführt.
diagnostics-failed-exit-code = Exitcode: { $code }
diagnostics-failed-signal = Das Programm wurde durch ein Signal beendet.
diagnostics-failed-start = { $program } konnte nicht gestartet werden: { $error }
diagnostics-failed-timed-out = { $program } wurde nach { $seconds } Sekunden abgebrochen
diagnostics-failed-too-large = die Ausgabe von { $program } ist zu lang
diagnostics-failed-read = { $path }: { $error }
diagnostics-failed-helper-missing = das Hilfsprogramm von Garuda Toolbox oder pkexec ist nicht installiert
diagnostics-failed-helper-start = das Hilfsprogramm konnte nicht gestartet werden: { $error }
diagnostics-failed-helper-too-long = die Antwort des Hilfsprogramms ist zu lang
diagnostics-failed-helper-pkexec = pkexec kann nicht ausgeführt werden: { $words }
diagnostics-failed-helper-ended = das Hilfsprogramm wurde { $ending } beendet: { $words }
diagnostics-failed-ending-code = mit Exitcode { $code }
diagnostics-failed-ending-signal = durch ein Signal
diagnostics-failed-helper-unreadable = die Antwort des Hilfsprogramms ist unlesbar
diagnostics-failed-helper-stopped = das Lesen wurde beendet, bevor das Hilfsprogramm geantwortet hat
diagnostics-failed-answer = Die Antwort des Hilfsprogramms von Garuda Toolbox konnte nicht verarbeitet werden: { $fault }
diagnostics-failed-answer-too-long = die Zeile ist mit { $length } Bytes länger als die erlaubten { $limit } Bytes
diagnostics-failed-not-installed = Ein weiteres benötigtes Programm ist nicht installiert.
diagnostics-failed-dismissed = Die Passwortabfrage wurde geschlossen.
diagnostics-failed-denied = Es wurden keine Root-Rechte erteilt.
diagnostics-failed-no-agent = Das Passwort konnte nicht abgefragt werden.
diagnostics-failed-helper-not-installed = Das Hilfsprogramm ist nicht installiert.
diagnostics-stopped = „{ $name }“ wurde vorzeitig beendet.
diagnostics-report-label = Diagnosebericht

# The report's header line. $time is when it came in, as 14:05.
diagnostics-lines =
    { $count ->
        [one] eine Zeile
       *[other] { $count } Zeilen
    }
diagnostics-collected = · erstellt um { $time } UTC · { $lines }
diagnostics-collected-unknown = · { $lines }
diagnostics-search = Bericht durchsuchen
diagnostics-search-clear = Suche leeren

diagnostics-copy = Bericht kopieren
diagnostics-share = Bericht teilen…
diagnostics-share-tooltip = Der Bericht wird verschlüsselt auf bin.garudalinux.org hochgeladen. Danach steht ein Link zum Teilen bereit.
diagnostics-report-copied = Bericht in die Zwischenablage kopiert.
