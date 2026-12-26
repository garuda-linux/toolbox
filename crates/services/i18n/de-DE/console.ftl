# The accessible name of the terminal, as Orca announces it.
console-terminal = Konsolenausgabe
console-leave-hint = Das Terminal mit Strg+Tab verlassen.
console-idle-hint = Beim nächsten Übernehmen erscheint hier die Ausgabe.
console-printed-nothing = Es gab keine Ausgabe.
console-cancel = Stoppen
console-continue = Paket bauen
# Above the review buttons, while a build waits for its answer.
console-review-hint = Unten stehen die Build-Dateien. „Paket bauen“ sendet y und Eingabe, danach wird das Paket gebaut. „Stoppen“ bricht den ganzen Vorgang ab.
# $lines is how many lines the Console keeps while build files are reviewed.
console-review-cut = Die Build-Dateien sind länger als die { $lines } Zeilen, die in die Konsole passen, daher fehlt ihr Anfang. Der Vorgang wurde gestoppt und das Paket wird nicht gebaut.
console-hide = Konsole ausblenden
console-resize = Höhe der Konsole ändern

console-output-menu = Aktionen für die Konsolenausgabe
console-copy-output = Ausgabe kopieren
console-share-output = Ausgabe teilen…
console-clear-output = Ausgabe leeren
console-output-copied = Ausgabe in die Zwischenablage kopiert.

console-status-running = Änderungen werden übernommen…
# A run that is no queue, such as a system update.
console-status-running-run = Läuft…
console-status-finished = Abgeschlossen
# After Stop, until the step that runs has ended.
console-status-stopping = Wird gestoppt…
console-status-succeeded = Alle Änderungen übernommen
# Steps that found nothing to do, such as a file already as wanted.
console-status-partly =
    { $count ->
        [one] Übernommen, 1 Schritt war schon erledigt
       *[other] Übernommen, { $count } Schritte waren schon erledigt
    }
console-status-nothing = Keine Änderungen nötig
# A dry run: no step ran.
console-status-tested = Testmodus: Es wurde nichts geändert
console-status-failed = Nicht alle Änderungen wurden übernommen
# No step ended well. The one that failed may have changed something.
console-status-none-applied = Die Änderungen konnten nicht übernommen werden
console-status-stopped = Vorzeitig gestoppt

# An edit of a config file. $file is the name of the file.
console-edit-running = { $file } wird bearbeitet
console-edit-closed = Editor für { $file } geschlossen
console-edit-cancelled = Bearbeiten von { $file } abgebrochen
console-edit-failed = Fehler im Editor für { $file }

# A run of the Services page. $unit is the name of the unit, as systemd names it.
console-start-running = { $unit } wird gestartet
console-start-done = { $unit } gestartet
console-start-failed = { $unit } konnte nicht gestartet werden
console-stop-running = { $unit } wird gestoppt
console-stop-done = { $unit } gestoppt
console-stop-failed = { $unit } konnte nicht gestoppt werden
console-restart-running = { $unit } wird neu gestartet
console-restart-done = { $unit } neu gestartet
console-restart-failed = { $unit } konnte nicht neu gestartet werden
console-reload-running = { $unit } wird neu geladen
console-reload-done = { $unit } neu geladen
console-reload-failed = { $unit } konnte nicht neu geladen werden
console-logs-running = Log von { $unit } wird gelesen
console-logs-done = Log von { $unit }
console-logs-failed = Log von { $unit } konnte nicht gelesen werden
console-unit-cancelled = Warten auf { $unit } abgebrochen
# The run was stopped before its step started, as at the password dialog.
console-unit-never-ran = Abgebrochen, an { $unit } wurde nichts geändert

# A test, such as ping, that changes nothing.
console-test-running = Läuft…
console-test-done = Test fertig
console-test-failed = Test mit Fehler beendet
console-test-stopped = Test gestoppt

console-busy = Es werden noch andere Änderungen übernommen, hier oder in einem Terminal. Erneut versuchen, sobald sie abgeschlossen sind.
# The window was killed or crashed during a run, the next one says so.
console-cut-off = Der letzte Vorgang wurde unterbrochen, weil das Fenster vorzeitig beendet wurde. Der Schritt, der gerade lief, wurde möglicherweise noch abgeschlossen, die folgenden wurden nicht ausgeführt. Vorgemerkte Änderungen, die dabei vielleicht nicht fertig wurden, bleiben vorgemerkt und tragen den Hinweis „Unterbrochen“.
# $unit is the name of the unit, $command what to type, such as systemctl --user daemon-reload.
console-older-unit-file = Die Unit-Datei von { $unit } wurde geändert, systemd verwendet aber noch die ältere Fassung. Zuerst { $command } in einem Terminal ausführen, danach den Dienst neu starten.
console-cancel-waits = Der Vorgang wird gestoppt, sobald die Passwortabfrage beantwortet ist.
console-others-run = Es werden noch andere Änderungen übernommen. Danach startet dieser Vorgang.
console-editing = Zum Fortfahren die Datei im Editor speichern und den Editor beenden.
console-editing-micro = Mit Strg+S speichern und mit Strg+Q den Editor beenden.
console-editing-nano = Mit Strg+S speichern und mit Strg+X den Editor beenden.
console-editing-vi = Esc drücken, :wq eingeben und mit der Eingabetaste speichern und den Editor beenden.
console-editing-emacs = Mit Strg+X Strg+S speichern und mit Strg+X Strg+C den Editor beenden.
console-editing-joe = Mit Strg+K X speichern und den Editor beenden.
console-editing-mcedit = Mit F2 speichern und mit F10 den Editor beenden.
# $unit is the unit that failed.
console-unit-log = { $unit } ist fehlgeschlagen. Das Protokoll nennt den Grund.
console-older-app = Garuda Toolbox wurde aktualisiert, während es geöffnet war. Änderungen lassen sich erst nach einem Neustart der App übernehmen und bleiben bis dahin vorgemerkt.
console-restart-app = Garuda Toolbox neu starten
# $reason is the helper's own words, shown as they are.
console-rejected = Das Hilfsprogramm hat die Änderungen abgelehnt: { $reason }

step-waiting = Wartet
step-running = Läuft
step-succeeded = Erledigt
# The step found nothing to do, such as a file already as wanted.
step-nothing-to-do = Nichts zu tun
# A dry run runs no step.
step-not-run = Nicht ausgeführt (Testmodus)
step-cancelled = Abgebrochen
# The run stopped before it came to the step.
step-never-ran = Nicht ausgeführt
step-failed-exit = Fehlgeschlagen (Exit-Code { $code })
step-failed-signal = Fehlgeschlagen (Signal { $signal })
step-failed-unknown = Fehlgeschlagen

# pkexec did not start the helper.
refusal-dismissed = Die Passwortabfrage wurde geschlossen. Es wurde nichts geändert.
refusal-denied = Die Passwortabfrage wurde geschlossen oder das Passwort nicht akzeptiert. Es wurde nichts geändert.
refusal-no-agent = Dieser Desktop konnte nicht nach dem Passwort fragen. Dazu braucht er einen polkit-Agenten, das Programm für die Passwortabfrage.
refusal-helper-missing = Das Hilfsprogramm von Garuda Toolbox fehlt. Das Paket garuda-toolbox neu installieren.
refusal-broken = pkexec lässt sich auf diesem System nicht ausführen. Details stehen im Log.

# The plan failed outside any step. $detail is the system's words.
helper-missing-secret = Für Schritt { $detail } fehlt ein Passwort.
helper-start = Das Hilfsprogramm konnte nicht gestartet werden: { $detail }
helper-pkexec = pkexec kann das Hilfsprogramm nicht starten: { $detail }
helper-no-pipes = Das Hilfsprogramm wurde ohne Ein- und Ausgabe gestartet.
helper-lost = Die Ausgabe des Hilfsprogramms konnte nicht verfolgt werden: { $detail }
helper-ended = Das Hilfsprogramm wurde beendet, bevor die Änderungen abgeschlossen waren: { $detail }
helper-user-steps = Die Schritte in der App wurden unerwartet abgebrochen: { $detail }

# Desktop notifications when the window is in the background.
notify-applied = Änderungen übernommen
notify-failed = Fehler beim Übernehmen
notify-applied-body = Garuda Toolbox hat die Änderungen übernommen.
notify-failed-body = Ein Schritt ist fehlgeschlagen. Details stehen in der Konsole.

# An install failed as a mirror no longer has a package file.
console-mirror-missing = Der Mirror bietet eine Datei für diese Installation nicht mehr an, weil die lokalen Paketdatenbanken veraltet sind. Nach einer Systemaktualisierung sind sie wieder auf dem neuesten Stand.
console-mirror-missing-queued = Der Mirror bietet eine Datei für diese Änderungen nicht mehr an, weil die lokalen Paketdatenbanken veraltet sind. Nach einer Systemaktualisierung sind sie wieder auf dem neuesten Stand. Danach lassen sich diese Änderungen erneut starten. Vorgemerkte Änderungen bleiben erhalten.
console-update-and-retry = System aktualisieren und erneut versuchen

# A step that failed or was stopped left the lock file of pacman.
console-database-locked = Die Datenbank von pacman ist gesperrt, daher können keine Pakete installiert oder entfernt werden. Falls gerade keine Paketverwaltung läuft, die Sperre unter „Wartung“ entfernen.
console-open-maintenance = Wartung öffnen
