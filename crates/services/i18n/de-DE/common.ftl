# Words shared by every part of the app.

# The app's name in title bars and the About page.
app-name = Garuda Toolbox

# The language's own name, shown in the language picker.
language-name = Deutsch (Deutschland)

# The ✕ in a search field and the button that empties a list's search.
search-clear = Suche leeren

# The title of a list that the search emptied, with the search as typed.
search-nothing-matches = Nichts passt zu „{ $search }“

# The button under a list whose picked filter hides every match of the search.
# $count is how many match with the filter off.
search-show-all-matches =
    { $count ->
        [one] Den Treffer zeigen
       *[other] Alle { $count } Treffer zeigen
    }

# The ✕ in a dialog's title bar.
dialog-close = Schließen

# The eye in a password field while its text shows as dots.
password-show = Passwort anzeigen
# The eye in a password field while its text shows.
password-hide = Passwort ausblenden

# Asked when the window is closed while changes are being applied.
close-running-question = Beenden, obwohl gerade Änderungen übernommen werden?
close-running-detail = Beim Beenden wird der Vorgang abgebrochen. Geschieht das mitten in einem Schritt, etwa bei einer Paketaktualisierung, kann das System danach beschädigt sein.
close-running-keep = Weiterlaufen lassen
close-running-quit = Abbrechen und beenden

# Asked when the window is closed while Config Files shows an edit that was not applied, or while the merge dialog holds an edited text. $files are the edited files, with commas between them.
close-edit-question = Beenden, ohne die Bearbeitung zu übernehmen?
close-edit-detail = Die Änderungen an { $files } wurden noch nicht übernommen. Beim Beenden gehen sie verloren.
close-edit-keep = Weiter bearbeiten
close-edit-quit = Verwerfen und beenden

# The banner of a page whose switches and menus wait while a plan runs.
common-plan-running = Solange Änderungen übernommen werden, lässt sich hier nichts ändern.
# The same banner while a test such as ping runs.
common-test-running = Solange ein Test läuft, lässt sich hier nichts ändern.
# The same banner while the log of a service is read.
common-log-running = Solange ein Log gelesen wird, lässt sich hier nichts ändern.
# The same banner while only the editor of a configuration file runs.
common-editor-open = Solange eine Konfigurationsdatei im Editor geöffnet ist, lässt sich hier nichts ändern.

# The button in a page's header, and the action of a banner that tells of a
# failed read.
common-read-again = Neu einlesen
# The name of a Read again button while a read runs.
common-reading = Wird eingelesen
# The button that closes a banner.
common-dismiss = Ausblenden
# The answer that closes a question and changes nothing.
common-cancel = Abbrechen
# Closes a dialog in place of Cancel once something was queued from it.
common-done = Fertig
# The note after a row's text was copied.
common-copied = In die Zwischenablage kopiert.
# A button that copies a row's value. $label is the row's label, such as Version.
common-copy-value = { $label } kopieren
# The button of a banner whose run has its output in the Console.
common-show-console = Konsole anzeigen
# The tag of a row with a queued change.
common-changes-with-apply = Vorgemerkt: ändern
common-installs-with-apply = Vorgemerkt: installieren
common-removes-with-apply = Vorgemerkt: entfernen
# A click ran nothing, as other changes are being applied.
common-busy-not-run = Es werden gerade andere Änderungen übernommen, daher wurde der Vorgang nicht gestartet. Erneut versuchen, sobald sie abgeschlossen sind.
# The same for a longer run, such as an update or a repair.
common-busy-not-started = Es werden gerade andere Änderungen übernommen, daher wurde der Vorgang nicht gestartet. Erneut starten, sobald sie abgeschlossen sind.

# The actions a row's menu may hold on any page.
row-open-website = Website öffnen
row-copy-name = Namen kopieren
row-show-logs = Logs anzeigen
# The menu of a row without a ⋮ button, opened by a right click.
row-menu = Aktionen für { $name }
# The ⋮ button at a row's right with the actions behind its visible one.
row-more = Weitere Aktionen für { $name }
# The caption left of a sort dropdown.
common-sort-by = Sortieren nach

# Why the protected list keeps an installed package, shown on its row.
protected-boot = Wird für den Systemstart benötigt
protected-root = Wird für Root-Rechte benötigt
protected-login = Wird zum Anmelden benötigt
protected-network = Wird für die Netzwerkverbindung benötigt
protected-package-manager = Wird zum Installieren und Aktualisieren von Software benötigt
protected-desktop = Wird vom Desktop benötigt
# $name is the package, $why one of the reasons above.
protected-refused = { $name } bleibt installiert. { $why }.
# $name is a dependency the removal would take along, $why one of the
# reasons above.
protected-along = Dabei würde auch { $name } entfernt, das aber installiert bleibt. { $why }.
# The button that closes the missing-catalog window.
missing-catalog-quit = Beenden
# The missing-catalog window: a title, what to do, then the missing folder and the reinstall command, each with a copy button.
missing-catalog-title = Garuda Toolbox ist nicht vollständig installiert
missing-catalog-body = Ein benötigter Ordner fehlt. Das Paket garuda-toolbox neu installieren und die App danach erneut starten.
missing-catalog-folder = Fehlender Ordner
missing-catalog-reinstall = Neu installieren mit
# Shown after Quit was confirmed during a run, until the cancelled run ends and the window closes.
close-stopping-title = Vorgang wird abgebrochen

number-decimal-mark = ,
size-b = { $value } B
size-kib = { $value } KiB
size-mib = { $value } MiB
size-gib = { $value } GiB
size-tib = { $value } TiB
size-pib = { $value } PiB
# What screen readers call a button that many rows have: $action is its text, such as Edit, $row the name of its row.
common-action-in-row = { $action }, { $row }
