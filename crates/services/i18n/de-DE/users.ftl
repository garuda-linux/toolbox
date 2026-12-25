page-users-subtitle = Benutzer anlegen, Passwörter setzen, Konten sperren und Gruppen ändern.
users-tabs = Reiter für Benutzer und Gruppen
users-tab-users = Benutzer
users-tab-groups = Gruppen
users-list-separator = {", "}

users-search = Benutzer suchen
users-search-hint = Suchen
users-search-detail = Durchsucht Benutzernamen, UIDs, vollständige Namen, Home-Verzeichnisse, Shells und Gruppen.
users-add = Benutzer hinzufügen…
users-regular-only = Nur reguläre Benutzer
users-regular-only-detail = Blendet System- und Dienstkonten aus.
users-sort = Benutzer sortieren
users-order-name = Benutzername
users-order-id = UID
users-order-full-name = Vollständiger Name
users-order-home = Home-Verzeichnis
users-order-shell = Login-Shell
# $shown is how many the filter and search let through, $count all accounts.
users-count = { $shown } von { $count } Konten
users-reading = Konten werden gelesen…
users-unavailable = Benutzerkonten sind nicht verfügbar
users-unavailable-detail = /etc/passwd und /etc/group konnten nicht gelesen werden.
# $filter is the name of the picked filter, $search what was typed.
users-nothing-in-filter = Kein Treffer für „{ $search }“ (Filter: { $filter })
users-nothing-in-filter-detail = Andere Konten passen zur Suche.
users-none-regular = Keine regulären Benutzer
users-none-regular-detail = Den Filter ausschalten, um auch Systemkonten anzuzeigen.
users-show-all = Alle Konten anzeigen
users-list = Benutzer
users-keys = Mit den Pfeiltasten ein Konto wählen und mit der Eingabetaste bearbeiten. Die Menütaste öffnet weitere Aktionen.

users-tag-you = Eigenes Konto
users-tag-locked = Gesperrt
users-tag-system = System
users-tag-removal = Vorgemerkt: entfernen
users-tag-lock = Vorgemerkt: sperren
users-tag-unlock = Vorgemerkt: entsperren
users-tag-queued =
    { $count ->
        [one] Vorgemerkt: 1 Änderung
       *[other] Vorgemerkt: { $count } Änderungen
    }
users-detail = UID { $uid }, Home-Verzeichnis { $home }, Shell { $shell }
users-groups-line = Gruppen: { $groups }
users-not-set = nicht gesetzt
users-edit = Bearbeiten…
users-password = Passwort setzen…
# What a screen reader hears for the row button above. $user is the account.
users-edit-named = { $user } bearbeiten…
users-more = Weitere Aktionen für { $user }
users-lock = Sperren
users-unlock = Entsperren
users-unqueue-lock = Nicht sperren
users-unqueue-unlock = Nicht entsperren
users-lock-unknown = Sperrstatus unbekannt
users-groups = Gruppen…
users-remove = Entfernen…
users-keep = Nicht entfernen
users-root = Root-Konten werden hier nicht geändert.

users-locks-loading = Gesperrte Konten werden abgefragt…
users-locks-dismissed = Gesperrte Konten sind nicht markiert, weil die Passwortabfrage geschlossen wurde.
users-locks-denied = Gesperrte Konten sind nicht markiert, weil das Passwort nicht eingegeben oder nicht angenommen wurde.
users-locks-no-agent = Gesperrte Konten sind nicht markiert, weil dieser Desktop nicht nach dem Passwort fragen konnte. Dazu braucht er einen polkit-Agenten, das Programm für die Passwortabfrage.
users-locks-helper-missing = Gesperrte Konten sind nicht markiert, weil ein Teil von Garuda Toolbox nicht installiert ist. Garuda Toolbox neu installieren.
users-locks-unknown = Gesperrte Konten sind nicht markiert, weil ihr Status nicht gelesen werden konnte.
users-locks-broken = Gesperrte Konten sind nicht markiert, weil pkexec, das Programm für die Passwortabfrage, nicht ausgeführt werden kann.

users-run-password-running = Das Passwort von { $user } wird gesetzt…
users-run-password-done = Das Passwort von { $user } wurde gesetzt.
users-run-password-failed = Das Passwort von { $user } konnte nicht gesetzt werden. Der Grund steht in der Konsole.
users-run-new-account-running = Das Konto { $user } wird angelegt…
users-run-new-account-done = Das Konto { $user } wurde angelegt.
users-run-new-account-failed = Das Konto { $user } konnte nicht angelegt werden. Der Grund steht in der Konsole.

users-refused-root = { $name } ist ein Root-Konto. Garuda Toolbox ändert es nicht.
users-refused-current-user = { $name } ist das aktuell angemeldete Konto. Es lässt sich nicht sperren oder entfernen.
users-refused-current-user-home = { $name } ist das aktuell angemeldete Konto. Das Home-Verzeichnis lässt sich nicht ändern, solange unter diesem Konto Programme laufen.
users-refused-own-account-unknown = Garuda Toolbox kann nicht feststellen, welches Konto aktuell angemeldet ist, und diese Änderung könnte es betreffen.
users-refused-system-account = { $name } ist ein Systemkonto. Nur reguläre Benutzerkonten lassen sich entfernen.
users-refused-outside-user-range = Die UID von { $name } liegt nicht zwischen 1000 und 60000, daher bleibt das Konto unverändert.
users-refused-last-admin = { $name } ist das letzte Administratorkonto. Ohne dieses Konto könnte niemand mehr das System verwalten.
users-refused-last-admin-lock = { $name } ist das letzte Administratorkonto. Wäre das Passwort gesperrt, könnte niemand mehr das System verwalten.
users-refused-lock-state-unknown = { $name } kann nicht gesperrt werden, solange unklar ist, welche Administratoren gesperrt sind.
users-refused-primary-group = { $name } ist die primäre Gruppe eines Benutzers und bleibt deshalb bestehen.
users-refused-system-group = { $name } ist eine Systemgruppe, auf die installierte Programme angewiesen sind.
users-refused-user-exists = Der Benutzer { $name } existiert bereits.
users-refused-group-exists = Die Gruppe { $name } existiert bereits.
users-refused-unknown-user = Der Benutzer { $name } existiert nicht.
users-refused-unknown-group = Eine der Gruppen existiert nicht oder ist zum Entfernen vorgemerkt.
users-refused-shell-not-listed = Diese Shell steht nicht in /etc/shells.
users-refused-shells-unread = /etc/shells konnte nicht gelesen werden, daher ist nicht bekannt, ob diese Shell darin steht.
users-refused-uid-invalid = Die UID muss eine ganze Zahl von 1 bis 60000 sein.
users-refused-uid-in-use = Diese UID ist bereits vergeben.
users-refused-uid-out-of-range = Reguläre Konten benötigen eine UID von 1000 bis 60000, Systemkonten eine unter 1000.
users-refused-home-taken = Dieses Home-Verzeichnis gehört bereits einem anderen Konto.
users-refused-home-inside-another = Dieses Verzeichnis liegt im Home-Verzeichnis eines anderen Kontos.
users-refused-home-around-another = In diesem Verzeichnis liegt das Home-Verzeichnis eines anderen Kontos.
users-refused-home-overlaps-own = Die Dateien lassen sich nicht in ein Verzeichnis verschieben, das im jetzigen Home-Verzeichnis liegt oder es enthält.
users-refused-home-not-deletable = Hier lassen sich nur Home-Verzeichnisse unter /home oder /srv löschen. Das Konto { $name } kann nur entfernt werden, wenn das Home-Verzeichnis erhalten bleibt.
users-refused-home-holds-another = Im Home-Verzeichnis von { $name } liegt das Home-Verzeichnis eines anderen Kontos, daher kann es nicht gelöscht werden. Das Konto lässt sich nur entfernen, wenn das Verzeichnis erhalten bleibt.
users-refused-user-leaving = { $name } ist zum Entfernen vorgemerkt, daher sind keine anderen Änderungen an dem Konto möglich. Zuerst das Entfernen zurücknehmen.
users-refused-group-leaving = Eine der Gruppen ist zum Entfernen vorgemerkt. Zuerst das Entfernen zurücknehmen.
users-refused-busy = Es werden noch andere Änderungen übernommen, deshalb wurde für { $name } nichts geändert. Erneut versuchen, sobald sie abgeschlossen sind.
users-refused-unavailable = Die Benutzerkonten dieses Systems konnten nicht gelesen werden.

users-name-empty = Einen Namen eingeben.
users-name-too-long = Der Name ist zu lang.
users-name-invalid-start = Der Name muss mit einem Kleinbuchstaben oder einem Unterstrich beginnen.
users-name-invalid-character = Nur Kleinbuchstaben, Ziffern, Bindestriche und Unterstriche sind erlaubt.
users-name-invalid = Der Name ist ungültig.

users-home-empty = Ein Verzeichnis eingeben.
users-home-too-long = Das Home-Verzeichnis ist zu lang.
users-home-not-absolute = Das Home-Verzeichnis muss ein absoluter Pfad sein, etwa /home/ada.
users-home-invalid-character = Das Home-Verzeichnis darf keine Doppelpunkte, Zeilenumbrüche oder anderen Steuerzeichen enthalten.
users-home-outer-blank = Das Home-Verzeichnis darf nicht mit einem Leerzeichen beginnen oder enden.
users-home-invalid-component = Das Home-Verzeichnis darf kein „..“, keinen einzelnen Punkt, keine doppelten Schrägstriche und keinen abschließenden Schrägstrich enthalten.
users-home-outside-roots = Das Home-Verzeichnis muss unter /home oder /srv liegen.

users-full-name-too-long = Der vollständige Name ist zu lang.
users-full-name-invalid-character = Der vollständige Name darf keine Doppelpunkte, Kommas, Gleichheitszeichen, Anführungszeichen, Zeilenumbrüche oder andere verborgene Zeichen enthalten.
users-full-name-leading-dash = Der vollständige Name darf nicht mit einem Bindestrich beginnen.
users-full-name-outer-blank = Der vollständige Name darf nicht mit einem Leerzeichen beginnen oder enden.

users-password-empty = Ein Passwort eingeben.
users-password-blank = Das Passwort darf nicht nur aus Leerzeichen bestehen.
users-password-too-long = Das Passwort ist zu lang.
users-password-control-character = Das Passwort darf keine Zeilenumbrüche oder anderen Steuerzeichen enthalten.
# Under the field, while the password is taken but short.
users-password-short = Dieses Passwort ist kurz. Ab acht Zeichen ist es schwerer zu erraten.
users-password-unlocks = Das Konto { $user } ist gesperrt. Ein neues Passwort entsperrt es.
users-password-mismatch = Die Passwörter stimmen nicht überein.

users-add-title = Benutzer hinzufügen
users-field-name = Benutzername
users-field-name-hint = Kleinbuchstaben, Ziffern, Bindestriche und Unterstriche, höchstens 32 Zeichen.
users-field-full-name = Vollständiger Name
users-field-full-name-hint = Optional. Das erste Wort wird als Benutzername vorgeschlagen, bis dort etwas anderes eingetragen wird.
users-field-shell = Login-Shell
users-field-shell-hint = Zur Wahl stehen nur Shells aus /etc/shells.
users-shell-default = Systemvorgabe
users-field-home = Home-Verzeichnis
users-field-home-hint = Optional, als absoluter Pfad. Leer lassen für das übliche Verzeichnis unter /home.
users-field-home-edit-hint = Ein absoluter Pfad, etwa /home/ada.
users-field-uid = UID
users-field-uid-hint = Optional. 1000 bis 60000 für reguläre Benutzer, unter 1000 für Systemkonten.
users-no-home = Kein Home-Verzeichnis
users-no-home-detail = Das Konto bekommt kein eigenes Verzeichnis.
users-system = Systemkonto
users-system-detail = Für Dienste, nicht für Personen. Das Konto erhält eine UID unter 1000 und kein Passwort. Der Filter „Nur reguläre Benutzer“ blendet es aus.
users-field-password = Passwort
users-field-repeat = Passwort wiederholen
users-admin = Administrator
# $group is the admin group, wheel.
users-admin-detail = Darf mit dem eigenen Passwort Software installieren und das System ändern. Der Benutzer wird dazu Mitglied der Gruppe { $group }.
users-other-groups = Zusätzliche Gruppen
users-groups-search = Gruppen suchen
users-add-note = Der Benutzer wird sofort angelegt. Dafür wird das eigene Passwort abgefragt.
users-add-confirm = Benutzer jetzt hinzufügen
users-add-more = Weitere Optionen
# Beside the greyed out "Add user now": the first thing it waits for.
users-add-why-no-name = Einen Benutzernamen eingeben.
users-add-why-bad-name = Der Benutzername ist ungültig. Der Grund steht darunter.
users-add-why-no-password = Ein Passwort eingeben.
users-add-why-no-repeat = Das Passwort wiederholen.
users-add-why-fields = Ein Feld oben enthält einen Fehler.
users-add-why-busy = Die laufenden Änderungen abwarten.

users-edit-title = { $user } bearbeiten
users-move-files = Dateien ins neue Verzeichnis verschieben
users-move-yes = Beim Übernehmen werden alle Dateien von { $old } nach { $new } verschoben. Das neue Verzeichnis darf noch nicht existieren und { $user } muss abgemeldet sein. Liegt es auf einem anderen Datenträger, werden alle Dateien kopiert. Das kann lange dauern.
users-move-no = Nur der Eintrag des Kontos wird geändert, alle Dateien bleiben in { $old }. { $new } muss bereits existieren, sonst hat { $user } nach der nächsten Anmeldung kein Home-Verzeichnis. Beim Übernehmen muss { $user } abgemeldet sein.
users-home-current-user = Das Home-Verzeichnis des eigenen Kontos lässt sich nicht ändern, solange unter diesem Konto Programme laufen.
users-edit-note = Die Änderungen bleiben vorgemerkt, bis sie übernommen werden.
users-queue-changes = Änderungen vormerken

users-password-title = Passwort von { $user } setzen
users-password-note = Das Passwort wird sofort gesetzt. Dafür wird das eigene Passwort abgefragt. Eine Meldung erscheint, sobald es gesetzt ist. Gespeichert wird es weder in den vorgemerkten Änderungen noch in einer Datei von Garuda Toolbox.
users-password-confirm = Passwort jetzt setzen

users-groups-title = Gruppen von { $user }
users-groups-note = Die Änderungen bleiben vorgemerkt, bis sie übernommen werden. Sie gelten ab der nächsten Anmeldung des Benutzers.
users-choice-detail = { $group } (GID { $gid }, Mitglieder: { $members })
users-choice-primary = { $group } (primäre Gruppe, GID { $gid }, Mitglieder: { $members })
users-choice-new = { $group } (neue Gruppe)

users-remove-title = Benutzer { $user } entfernen?
users-remove-goes = Der Benutzer wird erst beim Übernehmen entfernt. Dabei werden gelöscht:
users-remove-account = • Das Konto { $user } und sein Passwort
users-remove-group = • Die Gruppe { $user }, wenn der Benutzer ihr einziges Mitglied ist
users-remove-memberships = • Die Mitgliedschaft in diesen Gruppen: { $groups }
users-remove-home-goes = • Das Home-Verzeichnis { $home } mit allen Dateien darin und das Mail-Postfach
users-remove-home-stays = Das Home-Verzeichnis { $home } bleibt auf dem Datenträger.
users-remove-delete-home = Auch das Home-Verzeichnis löschen
users-remove-confirm = Entfernen vormerken

groups-search = Gruppen suchen
groups-search-hint = Suchen
groups-search-detail = Durchsucht Gruppennamen, GIDs und Mitglieder.
groups-add = Gruppe hinzufügen…
groups-hide-system = Systemgruppen ausblenden
groups-hide-system-detail = Gruppen ausblenden, die zu installierten Programmen gehören.
groups-nothing-in-filter = Kein Treffer für „{ $search }“ (Filter: { $filter })
groups-nothing-in-filter-detail = Andere Gruppen passen zur Suche.
groups-none-regular = Es gibt nur Systemgruppen
groups-none-regular-detail = Sie erscheinen, sobald Systemgruppen eingeblendet sind.
groups-show-all = Alle Gruppen anzeigen
groups-sort = Gruppen sortieren
groups-order-name = Gruppenname
groups-order-id = GID
groups-order-members = Meiste Mitglieder
groups-list = Gruppen
groups-reading = Gruppen werden gelesen…
groups-unavailable = Gruppen sind nicht verfügbar
groups-detail = GID { $gid }, Mitglieder: { $members }
groups-detail-empty = GID { $gid }, keine Mitglieder
groups-detail-new = Noch nicht angelegt
groups-tag-new = Vorgemerkt: anlegen
groups-tag-system = System
groups-tag-removed = Vorgemerkt: entfernen
groups-remove = Entfernen…
# What a screen reader hears for the row button above.
groups-remove-named = { $group } entfernen…
groups-unqueue-new = Nicht anlegen
groups-unqueue-new-named = { $group } nicht anlegen
groups-unqueue-removal = Nicht entfernen
groups-unqueue-removal-named = { $group } nicht entfernen
groups-remove-title = Gruppe { $group } entfernen?
groups-remove-detail = Alle Mitglieder werden aus der Gruppe entfernt. Dateien, die der Gruppe gehören, behalten deren GID. Gelöscht wird die Gruppe erst beim Übernehmen.
groups-remove-confirm = Entfernen vormerken

groups-add-title = Gruppe hinzufügen
groups-field-name = Gruppenname
groups-add-note = Die Gruppe wird erst beim Übernehmen angelegt. Benutzer lassen sich ihr schon vorher zuweisen.
groups-add-confirm = Gruppe vormerken
