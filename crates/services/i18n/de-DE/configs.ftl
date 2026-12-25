page-configs-subtitle = Bekannte Konfigurationsdateien des Systems und der installierten Apps.
configs-search = Konfigurationsdateien suchen
configs-search-detail = Durchsucht werden Namen, Pfade, Beschreibungen und die Dateien in Ordnern.
configs-reading = Konfigurationsdateien werden gesucht…
configs-unreadable = Die Liste der Konfigurationsdateien konnte nicht gelesen werden
configs-none = Keine der bekannten Konfigurationsdateien ist auf diesem System vorhanden
configs-list = Dateien: { $section }

configs-open-in-app = In der App öffnen
configs-edit = Bearbeiten
configs-view = Ansehen
configs-show-files = Dateien anzeigen
configs-hide-files = Dateien ausblenden
# $count is how many files the folder holds.
configs-files =
    { $count ->
        [one] 1 Datei
       *[other] { $count } Dateien
    }
configs-wiki-open = Wiki-Seite öffnen
configs-admin = Zum Speichern ist ein Administratorpasswort nötig
configs-read-only = Nur Ansicht, weil die Datei festlegt, wer das System verwalten darf oder was als root läuft
# $target is where the link leads.
configs-link = Symbolischer Link zu { $target }
configs-not-edited-dangling = Hier nicht bearbeitbar, weil der symbolische Link ins Leere führt
configs-not-edited-not-regular = Hier nicht bearbeitbar, weil der symbolische Link zu einem Ordner oder einer Spezialdatei führt
configs-not-edited-outside = Hier nicht bearbeitbar, weil der symbolische Link zu einer Paketdatei oder einer generierten Datei außerhalb der Konfigurationsordner des Systems führt

# $path names the file.
configs-problem-dismissed = { $path } wurde nicht gelesen, weil die Passwortabfrage geschlossen wurde.
configs-problem-denied = { $path } wurde nicht gelesen, weil die Passwortabfrage geschlossen oder das Passwort nicht angenommen wurde.
configs-problem-no-agent = { $path } wurde nicht gelesen, weil dieser Desktop nicht nach dem Passwort fragen konnte. Dazu braucht er einen polkit-Agenten, das Programm für die Passwortabfrage.
configs-problem-helper-missing = { $path } wurde nicht gelesen, weil das Hilfsprogramm von Garuda Toolbox fehlt. Garuda Toolbox neu installieren.
configs-problem-missing = { $path } existiert nicht mehr.
configs-problem-link = { $path } oder ein übergeordneter Ordner wurde während des Lesens durch einen symbolischen Link ersetzt, daher wurde der Vorgang abgebrochen. Den Pfad prüfen und den Vorgang wiederholen.
configs-problem-dangling = { $path } ist ein symbolischer Link, der ins Leere führt, daher gibt es nichts zu bearbeiten.
configs-problem-outside = { $path } ist ein symbolischer Link zu einer Paketdatei oder einer generierten Datei außerhalb der Konfigurationsordner des Systems. Solche Dateien lassen sich hier nicht bearbeiten.
configs-problem-not-regular = { $path } ist keine reguläre Datei.
configs-problem-too-large = { $path } ist größer als 1 MiB und kann hier nicht bearbeitet werden.
configs-problem-not-text = { $path } ist keine Textdatei und kann hier nicht bearbeitet werden.
configs-problem-not-writable = { $path } ist ein symbolischer Link zu einer Datei, die hier nur angezeigt und nicht bearbeitet werden kann.
configs-problem-no-editor = Es ist kein Terminal-Editor installiert. micro, nano oder vi installieren und danach erneut versuchen.
configs-problem-busy = In der Konsole läuft bereits ein anderer Vorgang. Erneut versuchen, wenn er abgeschlossen ist.
configs-problem-editor-failed = Der Editor wurde mit einem Fehler beendet. { $path } bleibt unverändert.
configs-problem-write-failed = { $path } wurde nicht geschrieben. Der Grund steht in der Konsole. Die Änderungen bleiben erhalten.
configs-problem-copy-failed = Die Arbeitskopie konnte nicht verwendet werden.
# The path of the kept edit stands below.
configs-problem-edit-not-text = { $path } bleibt unverändert, weil die bearbeitete Fassung keine Textdatei mehr ist. Sie wurde hier aufbewahrt:
configs-problem-edit-too-large = { $path } bleibt unverändert, weil die bearbeitete Fassung größer als 1 MiB ist. Sie wurde hier aufbewahrt:
configs-problem-edit-unread = { $path } bleibt unverändert, weil die bearbeitete Fassung nicht gelesen werden konnte. Sie wurde hier aufbewahrt:
configs-problem-broken = { $path } wurde nicht gelesen, weil sich pkexec auf diesem System nicht ausführen lässt. Details stehen im Log.
configs-problem-failed = Bei { $path } ist unerwartet ein Fehler aufgetreten. Erneut versuchen.
configs-problem-helper-start = { $path } wurde nicht gelesen, weil das Hilfsprogramm von Garuda Toolbox nicht gestartet werden konnte.
configs-problem-helper-too-long = { $path } wurde nicht gelesen, weil die Antwort des Hilfsprogramms von Garuda Toolbox zu lang ist.
configs-problem-helper-pkexec = { $path } wurde nicht gelesen, weil pkexec hier nicht ausgeführt werden kann.
configs-problem-helper-ended = { $path } wurde nicht gelesen, weil das Hilfsprogramm von Garuda Toolbox fehlgeschlagen ist.
configs-problem-helper-unreadable = { $path } wurde nicht gelesen, weil die Antwort des Hilfsprogramms von Garuda Toolbox nicht lesbar ist.
configs-problem-helper-stopped = { $path } wurde nicht gelesen, weil das Lesen beendet wurde, bevor das Hilfsprogramm geantwortet hat.
configs-problem-read-only = Diese Datei legt fest, wer das System verwalten darf oder was als root läuft, und wird deshalb hier nur angezeigt. Sie lässt sich in einem Terminal mit sudo bearbeiten.
configs-problem-read-failed = { $path } konnte nicht gelesen werden.
configs-problem-no-home = { $path } wurde nicht gelesen, weil dieses Konto kein Home-Verzeichnis hat.
configs-problem-cancelled = Das Lesen von { $path } wurde abgebrochen.
configs-view-too-large = { $path } ist größer als 1 MiB und kann hier nicht angezeigt werden.
configs-view-not-text = { $path } ist keine Textdatei und kann hier nicht angezeigt werden.
configs-view-busy = Es wird noch eine andere Datei gelesen. Erneut versuchen, sobald sie angezeigt wird.

# $editor names the editor, $backup where the previous version is kept.
configs-status-reading = { $path } wird gelesen…
configs-status-editing = { $path } ist in der Konsole mit { $editor } geöffnet. Zum Fortfahren die Datei speichern und den Editor beenden.
configs-status-comparing = Die Arbeitskopie wird mit { $path } verglichen…
configs-status-review = Die Änderungen an { $path } müssen noch geprüft werden.
configs-status-writing = { $path } wird geschrieben…
configs-status-saved = { $path } wurde gespeichert. Die vorherige Version wurde als { $backup } gesichert.
configs-status-unchanged = { $path } ist unverändert. Es gibt nichts zu speichern.
configs-cancel-edit = Bearbeitung abbrechen
configs-review = Änderungen prüfen

configs-review-title = Änderungen an { $path } speichern?
# $target is the file the link leads to.
configs-review-link = { $path } ist ein symbolischer Link. Beim Speichern wird nur die Zieldatei { $target } geändert, der Link selbst bleibt unverändert.
configs-review-summary = Hinzugefügte Zeilen: { $added }. Entfernte Zeilen: { $removed }. Zum Speichern ist ein Administratorpasswort nötig. Die aktuelle Fassung wird als { $backup } gesichert.
configs-review-summary-home = Hinzugefügte Zeilen: { $added }. Entfernte Zeilen: { $removed }. Die aktuelle Fassung wird als { $backup } gesichert.
configs-review-write-failed = { $path } wurde nicht geschrieben. Der Grund steht in der Konsole. Falls die Datei inzwischen geändert wurde, mit „Erneut vergleichen“ die Unterschiede zum aktuellen Stand anzeigen.
configs-review-diff = Die Änderungen: hinzugefügte Zeilen beginnen mit einem Pluszeichen, entfernte mit einem Minuszeichen
configs-save = Speichern
configs-compare-again = Erneut vergleichen
configs-discard = Verwerfen
configs-discard-ask = Verwerfen…
configs-discard-title = Änderungen verwerfen?
configs-discard-question = Die Änderungen an { $path } gehen verloren. Die Datei bleibt unverändert.
configs-discard-keep = Weiter bearbeiten
configs-review-close = Schließen und Änderungen behalten
configs-review-lines =
    { $count ->
        [one] Zeile { $first }
       *[other] Zeilen { $first } bis { $last }
    }

configs-view-title = Inhalt von { $path }
configs-view-link = { $path } ist ein symbolischer Link. Angezeigt wird der Inhalt der Zieldatei { $target }.
configs-copy-all = Alles kopieren
configs-close = Schließen
# Why a click on a row did nothing.
configs-refused-unknown = Diese Datei kann hier nicht geöffnet werden.
