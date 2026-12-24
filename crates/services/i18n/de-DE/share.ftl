# Sharing a text as an encrypted paste: the Diagnostics report or the
# Console's output. $subject is "report" or "output".

share-link-copied = Link in die Zwischenablage kopiert.
share-delete-link-copied = Löschlink in die Zwischenablage kopiert.

# The question before an upload.
share-upload-question =
    { $subject ->
        [report] Diesen Bericht hochladen?
       *[output] Diese Ausgabe hochladen?
    }
share-upload-where = Der folgende Text wird an bin.garudalinux.org gesendet. Er wird auf diesem Computer verschlüsselt, sodass der Server ihn nicht lesen kann. Wer den Link hat, kann ihn aber lesen. Der Server löscht ihn nach einem Monat.
share-upload-check = Den Text auf weitere Angaben prüfen, die nicht geteilt werden sollen. Die Suche markiert jeden Treffer.
share-upload-replaced-none = Im Text wurden keine Angaben gefunden, die Rückschlüsse auf den Benutzer oder diesen Computer zulassen.
share-upload-user-unread = Der Benutzername konnte nicht ermittelt und daher nicht ersetzt werden. Mit der Suche prüfen, ob er im Text vorkommt.
share-upload-replaced =
    { $count ->
        [one] Eine Angabe zum Benutzer oder zu diesem Computer wurde ersetzt, etwa der Benutzername, der Rechnername, eine Seriennummer oder eine öffentliche Adresse.
       *[other] { $count } Angaben zum Benutzer oder zu diesem Computer wurden ersetzt, etwa der Benutzername, der Rechnername, Seriennummern und öffentliche Adressen.
    }
share-upload-search = Text durchsuchen
share-upload-search-clear = Suche leeren
share-upload-search-next = Nächster Treffer
share-upload-search-count = { $current } von { $count }
share-upload-text = Hochzuladender Text
share-upload-confirm = Hochladen

# The upload and its link.
share-uploading =
    { $subject ->
        [report] Der Bericht wird hochgeladen…
       *[output] Die Ausgabe wird hochgeladen…
    }
share-copy-link = Link kopieren
# The row after an upload.
share-uploaded-short = Hochgeladen.
share-link-actions = Weitere Aktionen für den Link
share-open-link = Im Browser öffnen
share-copy-delete-link = Löschlink kopieren
share-delete-now = Jetzt löschen…
share-delete-question =
    { $subject ->
        [report] Den Bericht vom Server löschen?
       *[output] Die Ausgabe vom Server löschen?
    }
share-delete-detail = Danach kann niemand mehr den Link öffnen. Zum Löschen wird der Löschlink im Browser aufgerufen.
share-delete-confirm = Löschen

# Why an upload failed. $detail is the system's or the server's words.
share-upload-network = Das Hochladen ist fehlgeschlagen, da bin.garudalinux.org nicht erreichbar ist. Die Netzwerkverbindung prüfen.
share-upload-refused =
    { $subject ->
        [report] Das Hochladen ist fehlgeschlagen. Der Paste-Dienst hat den Bericht abgelehnt, zum Beispiel weil er zu groß ist.
       *[output] Das Hochladen ist fehlgeschlagen. Der Paste-Dienst hat die Ausgabe abgelehnt, zum Beispiel weil sie zu groß ist.
    }
share-upload-bad-answer = Das Hochladen ist fehlgeschlagen, da der Paste-Dienst eine unerwartete Antwort gesendet hat.
share-upload-seal =
    { $subject ->
        [report] Der Bericht konnte nicht verschlüsselt und daher nicht hochgeladen werden.
       *[output] Die Ausgabe konnte nicht verschlüsselt und daher nicht hochgeladen werden.
    }
share-upload-stopped = Das Hochladen ist wegen eines Fehlers in Garuda Toolbox fehlgeschlagen. Der Fehler sollte im Forum oder im Issue-Tracker gemeldet werden.
share-upload-detail = { $problem } ({ $detail })
