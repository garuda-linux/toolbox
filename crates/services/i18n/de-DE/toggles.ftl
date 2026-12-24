# The catalog toggle pages (Components, …).

toggles-search = Diese Seite durchsuchen
# The chip that shows every section.
toggles-all = Alle
# $search is what the user typed.
toggles-nothing-matches-detail = Kein Eintrag dieser Seite enthält „{ $search }“ im Namen oder in der Beschreibung.
# A chip picked a section without a match while other sections have some. $section is the section's title, $search what the user typed.
toggles-nothing-in-section = Keine Treffer in { $section }
toggles-nothing-in-section-detail = In anderen Abschnitten gibt es Einträge mit „{ $search }“ im Namen oder in der Beschreibung.
# $on and $total are counts of the entries of a section, a chip or the page, shown as "2/8".
toggles-section-count = { $on }/{ $total }
# The count while some states could not be read, so how many are on is not known. $total is the count of entries.
toggles-section-count-unread = ?/{ $total }
toggles-unknown =
    { $count ->
        [one] Der Zustand eines Eintrags konnte nicht gelesen werden und wird möglicherweise falsch angezeigt.
       *[other] Der Zustand von { $count } Einträgen konnte nicht gelesen werden und wird möglicherweise falsch angezeigt.
    }
toggles-state-unknown = Zustand unbekannt.
toggles-state-unknown-tag = Zustand unbekannt
# $names lists the titles of the entries, joined by commas.
toggles-needs = Benötigt { $names }
toggles-needs-any = Benötigt eines davon: { $names }
toggles-turns-on = Wird beim Übernehmen eingeschaltet
toggles-enable = Aktivieren
toggles-disable = Deaktivieren
toggles-turns-off = Wird beim Übernehmen ausgeschaltet
# A note after a click: $entry was turned on, its rival $name could not be turned off. $why is the sentence with the reason.
toggles-rival-stays-on = { $name } ist nicht mit { $entry } vereinbar, bleibt aber eingeschaltet. { $why }
# Beside the title of a setting that is on, as "Installed" is beside a package.
toggles-enabled = Aktiviert

# Why the catalog could not be loaded.
toggles-problem-reason = Die Liste konnte nicht geladen werden. { $reason }

# A catalog file that failed to load, then the entry in it and its problem.
# $value is the value the file holds, such as a name, a path or a number.
catalog-error-read = { $path }: { $error }
catalog-error-syntax = { $source }: { $error }
catalog-error-entry = { $source }: Eintrag „{ $id }“: { $problem }
catalog-check-package = das Paket { $name }
catalog-check-service = den Dienst { $name }
catalog-check-user-service = den Benutzerdienst { $name }
catalog-check-group = die Gruppe { $name }
catalog-check-user-config = die Benutzerkonfiguration { $edit }
catalog-problem-duplicate-check = ein anderer Eintrag prüft bereits { $value }
catalog-problem-bad-name = { $kind } `{ $value }` ist ungültig: { $reason }
catalog-problem-bad-id = die Kennung besteht aus Wörtern in Kleinbuchstaben, verbunden durch Bindestriche
catalog-problem-duplicate-id = die Kennung wird zweimal verwendet
catalog-problem-duplicate-path = ein anderer Eintrag verweist bereits auf „{ $value }“
catalog-problem-admin-group = die Gruppe „{ $value }“ gewährt Root-Rechte und lässt sich nur auf der Seite „Benutzer und Gruppen“ ändern
catalog-problem-empty-name = der Name ist leer
catalog-problem-empty-title = der Titel ist leer
catalog-problem-empty-description = die Beschreibung ist leer
catalog-problem-hidden-character = „{ $value }“ enthält ein verborgenes Zeichen
catalog-problem-empty-icon = das Symbol ist leer
catalog-problem-no-entries = keine Einträge
catalog-problem-empty-requirement = die Liste der Voraussetzungen ist leer
catalog-problem-unknown-requirement = benötigt „{ $value }“, aber diesen Eintrag gibt es im Katalog nicht
catalog-problem-requirement-repeats = benötigt „{ $value }“ zweimal
catalog-problem-requires-itself = der Eintrag benötigt sich selbst
catalog-problem-requirement-cycle = die Voraussetzungen bilden einen Kreis: { $value }
catalog-problem-no-files = keine Dateien
catalog-problem-outside-skel = „{ $value }“ liegt nicht unter /etc/skel/
catalog-problem-parent-component = „{ $value }“ enthält „..“
catalog-problem-not-writable = „{ $value }“ muss root gehören, darf nicht read_only sein und muss in toolbox_plan::WRITABLE_CONFIG_FILES oder WRITABLE_CONFIG_FOLDERS stehen
catalog-problem-read-only-writable = „{ $value }“ ist read_only und darf deshalb weder in toolbox_plan::WRITABLE_CONFIG_FILES oder WRITABLE_CONFIG_FOLDERS stehen noch in einem dieser Ordner liegen
catalog-problem-read-only-home = read_only ist nur bei Pfaden möglich, die root gehören
catalog-problem-empty-content = der Inhalt ist leer
catalog-problem-reload-without-user-config = reload ist nur mit einer Prüfung vom Typ user-file, user-ini oder user-json möglich
catalog-problem-unknown-reload = unbekannter Wert „{ $value }“ für reload, bekannt ist nur kwin
catalog-problem-restart-without-user-config = restart-user-units ist nur mit einer Prüfung vom Typ user-file, user-ini oder user-json möglich
catalog-problem-restart-repeats = „{ $value }“ steht zweimal in restart-user-units
catalog-problem-empty-desktop = die Liste der Desktops ist leer oder enthält einen leeren Namen
catalog-problem-also-without-package = „also“ ist nur mit einer Paketprüfung möglich
catalog-problem-empty-also = die Liste „also“ ist leer
catalog-problem-also-repeats = „{ $value }“ steht zweimal in der Liste „also“
catalog-problem-empty-conflicts = die Liste der Konflikte ist leer
catalog-problem-conflict-repeats = „{ $value }“ steht zweimal in der Liste „conflicts“
catalog-problem-unknown-conflict = steht im Konflikt mit „{ $value }“, aber diesen Eintrag gibt es im Katalog nicht
catalog-problem-conflicts-itself = der Eintrag steht im Konflikt mit sich selbst
catalog-problem-conflicts-requirement = steht im Konflikt mit „{ $value }“, benötigt diesen Eintrag aber auch
catalog-problem-bad-icon = das Symbol „{ $value }“ ist kein einfacher Dateiname
catalog-problem-missing-icon = das Symbol „{ $value }“ fehlt im Symbolordner
catalog-problem-bad-glyph = das Glyph „{ $value }“ ist kein freedesktop-Symbolname
catalog-problem-protected-also = das Paket „{ $value }“ in der Liste „also“ ist geschützt, daher ließe sich der Eintrag nie ausschalten
catalog-problem-bad-url = die URL „{ $value }“ ist kein einfacher https-Link
catalog-problem-bad-colour = „{ $value }“ ist keine Farbe der Form #rrggbb
catalog-problem-ansi-count = ansi enthält { $value } Farben, nötig sind 16
catalog-problem-empty-licence = die Lizenz ist leer
catalog-problem-home-path-empty = der Pfad im Home-Verzeichnis ist leer
catalog-problem-home-path-too-long = der Pfad im Home-Verzeichnis ist länger als { $value } Bytes
catalog-problem-home-path-absolute = der Pfad im Home-Verzeichnis `{ $value }` ist absolut, er muss relativ zum Home-Verzeichnis sein
catalog-problem-home-path-invalid-character = der Pfad im Home-Verzeichnis enthält `{ $value }`
catalog-problem-home-path-invalid-component = der Pfad im Home-Verzeichnis `{ $value }` enthält einen leeren Bestandteil, `.` oder `..`
catalog-problem-config-word-empty = der Schlüssel oder Wert ist leer
catalog-problem-config-word-too-long = der Schlüssel oder Wert ist länger als { $value } Bytes
catalog-problem-config-word-invalid-character = der Schlüssel oder Wert enthält `{ $value }`
catalog-problem-config-word-padded = der Schlüssel oder Wert `{ $value }` beginnt oder endet mit einem Leerzeichen
catalog-problem-config-text-too-large = die Datei ist größer als { $value } Bytes
catalog-problem-config-text-not-text = die Datei ist keine Textdatei
catalog-problem-config-path-empty = der Pfad der Konfigurationsdatei ist leer
catalog-problem-config-path-too-long = der Pfad der Konfigurationsdatei ist länger als { $value } Bytes
catalog-problem-config-path-relative = der Pfad der Konfigurationsdatei `{ $value }` ist nicht absolut
catalog-problem-config-path-invalid-character = der Pfad der Konfigurationsdatei enthält `{ $value }`
catalog-problem-config-path-invalid-component = der Pfad der Konfigurationsdatei `{ $value }` enthält einen leeren oder zu langen Bestandteil, `.` oder `..`
catalog-problem-config-path-outside-roots = der Pfad der Konfigurationsdatei `{ $value }` liegt außerhalb der Ordner, in denen Garuda Toolbox Dateien bearbeitet
catalog-problem-config-path-withheld = `{ $value }` wird nie als Konfigurationsdatei gelesen oder geschrieben
