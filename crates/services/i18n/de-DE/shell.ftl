sidebar-collapse = Seitenleiste einklappen
sidebar-expand = Seitenleiste ausklappen
sidebar-menu = Menü
sidebar-search = Suchen

console-title = Konsole
console-idle = Es werden keine Änderungen übernommen

# The command palette (Ctrl+K).
palette-search = Seiten, Einstellungen, Dienste, Apps und Pakete durchsuchen
palette-no-match = Nichts gefunden
palette-no-match-detail = Die Palette durchsucht Seiten, Befehle, Einstellungen, Dienste, Konfigurationsdateien, Wartungsaufgaben, Apps und Pakete.
# Labels over the palette's groups of rows. The Maintenance group takes
# the page's name.
palette-group-pages = Seiten
palette-group-commands = Befehle
palette-group-apps = Apps
palette-group-packages = Pakete
palette-group-aur = AUR
# The keys a shortcut in the command palette names, as they are labelled on a keyboard.
key-ctrl = Strg
key-enter = Eingabe
# The last row of a group that shows only its best rows. $count is how many rows the group has, $page the name of the page that lists them all.
palette-show-all = Alle { $count } auf der Seite „{ $page }“ zeigen
# The last row of a group that shows only its best rows, which shows the rest right there. $count is how many rows the group has.
palette-show-all-here = Alle { $count } zeigen
command-apply = Änderungen übernehmen
command-toggle-sidebar = Seitenleiste ein- oder ausblenden
command-toggle-console = Konsole ein- oder ausblenden
command-open-palette = Befehlspalette
command-review-changes = Änderungen prüfen
command-quit = Beenden
command-focus-search = Diese Seite durchsuchen
command-help = Hilfe zu dieser Seite
command-report-bug = Fehler melden…
command-clear-changes = Alle Änderungen verwerfen
command-zoom-in = Vergrößern
command-zoom-out = Verkleinern
command-zoom-reset = Originalgröße

appmenu-file = Datei
appmenu-view = Ansicht
appmenu-go = Gehe zu
appmenu-settings = Einstellungen
appmenu-help = Hilfe
appmenu-configure = Garuda Toolbox einrichten…
appmenu-handbook = Handbuch zu Garuda Toolbox
appmenu-about = Über Garuda Toolbox
appmenu-review-and-apply = Prüfen und übernehmen…
appmenu-clear-changes = Alle Änderungen verwerfen…
appmenu-sidebar-expanded = Ausgeklappte Seitenleiste

# Notes at the top right of the page about background results.
toast-name = Benachrichtigung
toast-plan-succeeded = Die Änderungen wurden übernommen.
toast-plan-failed = Ein Schritt ist fehlgeschlagen. Details stehen in der Konsole.
# The user clicked Stop while packages were installed. $packages are their
# names, comma separated. $command installs them again, such as
# "sudo pacman -S figlet".
toast-install-stopped = Die Installation wurde gestoppt, die Einrichtung von { $packages } ist daher möglicherweise unvollständig. Eine erneute Installation im Terminal behebt das: { $command }
toast-link-failed = Der Link konnte nicht geöffnet werden.
settings-not-saved = Eine Einstellung konnte nicht gespeichert werden: { $cause }
settings-thread-gone = Einstellungen können erst nach einem Neustart von Garuda Toolbox wieder gespeichert werden. Was bis dahin geändert wird, geht beim Beenden verloren.
toast-queue-not-saved = Die vorgemerkten Änderungen konnten nicht gespeichert werden und gehen beim Beenden der App verloren: { $cause }
# A garuda-toolbox queue command changed the window's queued changes.
toast-queue-edited-outside = Die vorgemerkten Änderungen wurden über die Befehlszeile geändert.
# Another window, or a command that did not reach this window, changed the queued changes.
toast-queue-edited-elsewhere = Die vorgemerkten Änderungen wurden außerhalb dieses Fensters geändert.
# Several queued changes that belong together left the queue at once.
# $changes are their sentences, as the list of the changes shows them.
toast-taken-back = Zurückgenommen: { $changes }
# A queued removal should have deleted the home folder of $user too, but the
# account was removed outside the app before the queue was applied.
toast-user-gone-home-stays = { $user } wurde bereits entfernt. Das Home-Verzeichnis /home/{ $user } ist noch vorhanden und wurde nicht gelöscht.
toast-user-gone = { $user } wurde bereits entfernt. /home/{ $user } ist nicht vorhanden. Falls das Home-Verzeichnis an einem anderen Ort liegt, wurde es nicht gelöscht.
# A page's rule refuses a queued change by now. $change is the change as the
# list of the changes words it, $why the sentence of that page.
toast-change-rejected = Nicht mehr vorgemerkt: { $change }. { $why }
toast-boot-repair-hidden = Die Boot-Reparatur ist nur im Live-System verfügbar. Um sie hier zu testen, dieses Fenster schließen und die App mit --boot-repair starten.
# Another start of the app asked for a report.
toast-upload-question-open = Eine Frage zum Hochladen ist noch offen, daher wurde kein neuer Bericht erstellt. Zuerst diese Frage beantworten.
# A program the app started, such as the installer or a Maintenance tool,
# ended with an error. $name is its program name.
toast-tool-failed = { $name } wurde mit einem Fehler beendet. Details stehen in der Logdatei.
toast-tool-not-started = { $name } konnte nicht gestartet werden: { $reason }
# After Copy name in a row menu.
toast-copied = „{ $name }“ in die Zwischenablage kopiert.

# The names of the window's parts for screen readers.
pane-sidebar = Seiten
pane-page = Seite
pane-console = Konsole
pane-changes = Zu übernehmende Änderungen
