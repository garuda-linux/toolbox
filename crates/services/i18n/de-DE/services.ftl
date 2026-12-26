page-services-subtitle = System- und Benutzerdienste starten, stoppen und aktivieren.
services-system = System
services-user = Benutzer
services-scope = Angezeigte Dienste
services-search = Dienste suchen
services-show-running = Laufend
services-show-enabled = Aktiviert
# Units that could start at boot but do not. A static unit has no such switch.
services-show-disabled = Deaktiviert
# Units that cannot start at all.
services-show-masked = Maskiert
# Units that are stopped and did not fail, systemd's "inactive (dead)".
services-show-dead = Inaktiv
services-show-failed = Fehlgeschlagen
services-show-all = Alle
services-sort = Dienste sortieren
services-sort-name = Name
services-sort-state = Probleme zuerst
services-reading = Dienste werden eingelesen…
services-none = Keine passenden Dienste.
services-unavailable = systemd ist nicht erreichbar.
services-denied = Keine Berechtigung, die Dienste zu lesen.
services-failed = Die Dienste konnten nicht gelesen werden.
services-user-unavailable = Die systemd-Instanz des Benutzers ist nicht erreichbar.
services-user-denied = Keine Berechtigung, die Benutzerdienste zu lesen.
services-user-failed = Die Benutzerdienste konnten nicht gelesen werden.
services-none-detail = Die Suche oder die Filter ändern, um mehr Dienste zu sehen.
services-nothing-in-filter = Kein Dienst unter { $filter }
services-nothing-in-filter-detail = Andere Dienste passen zur Suche.
services-not-listed = { $name } steht nicht mehr in der Liste der Dienste, daher wurde nichts vorgemerkt.
# Why an action of a unit's menu cannot be picked, shown on hover.
services-why-busy = Erst möglich, wenn die laufenden Änderungen abgeschlossen sind.
services-why-masked = Ein maskierter Dienst kann nicht gestartet werden. Zuerst demaskieren.
services-why-masked-at-boot = Ein maskierter Dienst kann nicht aktiviert werden. Zuerst demaskieren.
services-why-masked-at-runtime = Dieser Dienst wurde zur Laufzeit von einem Programm oder von systemd selbst maskiert. Mit „Demaskieren“ lässt sich das nicht aufheben.
services-why-not-running = Nur ein laufender Dienst kann seine Konfiguration neu laden.
services-why-no-reload = Dieser Dienst kann seine Konfiguration nicht neu laden. Stattdessen neu starten.
services-why-running = Der Dienst läuft bereits.
services-why-stopped = Der Dienst läuft nicht.
services-why-own-file = systemd kann diesen Dienst nicht maskieren, weil seine Unit-Datei dort liegt, wo die Maskierung angelegt würde. Den Dienst stattdessen deaktivieren oder die Datei entfernen.
services-why-starts-with-apply = Dieser Dienst ist zum Aktivieren vorgemerkt und kann deshalb nicht maskiert werden. Zuerst den Schalter zurückstellen.
services-at-boot = Beim Systemstart
# The same switch for the units of an account, which start with its session.
services-at-login = Bei der Anmeldung
# $unit is a unit name such as sshd.service.
services-start-at-boot = { $unit } beim Systemstart starten
# $unit is a unit name such as syncthing.service.
services-start-at-login = { $unit } bei der Anmeldung starten

# $name is the unit's name, such as sshd.service.
services-actions = Aktionen für { $name }
services-now = Sofort
services-with-apply = Beim Übernehmen
services-start = Starten
services-stop = Stoppen
services-restart = Neu starten
services-reload = Neu laden
services-mask = Maskieren
services-unmask = Demaskieren
services-disable = Deaktivieren

services-enables = Vorgemerkt: aktivieren
services-disables = Vorgemerkt: deaktivieren
services-masks = Vorgemerkt: maskieren
services-unmasks = Vorgemerkt: demaskieren

# The unit's state. A detail in brackets says what it does right now.
services-active-active = Läuft
services-active-failed = Fehlgeschlagen
services-active-activating = Wird gestartet
services-active-deactivating = Wird gestoppt
services-active-reloading = Wird neu geladen
services-active-inactive = Gestoppt
services-active-maintenance = Räumt auf
services-active-refreshing = Wird aktualisiert
services-active-other = Unbekannter Zustand
services-finished = Aktiv (fertig)
# $state is the state above, $detail one of the words below.
services-state-detail = { $state } ({ $detail })
services-sub-running = läuft
services-sub-exited = beendet
services-sub-listening = wartet auf eine Verbindung
services-sub-waiting = wartet auf ein Ereignis
services-sub-active = aktiv
services-sub-mounted = eingehängt
services-sub-plugged = angeschlossen
services-sub-elapsed = abgelaufen
services-sub-abandoned = aufgegeben
services-sub-failed = fehlgeschlagen
services-sub-cleaning = räumt auf
services-sub-dead = läuft nicht
services-sub-starting = startet
services-sub-stopping = stoppt
services-sub-reloading = lädt neu
services-sub-restarting = startet neu

services-file-static = Startet bei Bedarf
services-file-masked = Maskiert
services-file-masked-runtime = Zur Laufzeit maskiert
services-file-indirect = Indirekt
services-file-generated = Erzeugt
services-file-linked = Verlinkt
services-file-alias = Alias
services-file-transient = Temporär
services-file-bad = Unlesbare Datei
services-file-unknown = Dateizustand unbekannt
services-file-other = Anderer Dateizustand
services-file-static-hint = Lässt sich nicht aktivieren. Der Dienst startet, sobald ein anderer Dienst oder das System ihn anfordert.
services-file-masked-hint = Gesperrt. Der Dienst kann nicht gestartet werden, auch nicht durch einen anderen Dienst.
services-file-masked-runtime-hint = Gesperrt bis zum nächsten Neustart oder bis das verantwortliche Programm die Maskierung aufhebt. Mit „Demaskieren“ lässt sie sich nicht aufheben.
services-file-indirect-hint = Startet über einen anderen Dienst oder einen Timer, nicht von selbst.
services-file-generated-hint = Von systemd aus einer anderen Datei erzeugt, zum Beispiel aus /etc/fstab oder einem Autostart-Eintrag.
services-file-linked-hint = Die Unit-Datei liegt außerhalb der Ordner für Dienste und ist über einen symbolischen Link eingebunden.
services-file-alias-hint = Ein weiterer Name für einen Dienst, der unter seinem eigenen Namen aufgeführt ist.
services-file-transient-hint = Von einem Programm zur Laufzeit erzeugt. Nach einem Neustart ist er verschwunden.
services-file-bad-hint = systemd konnte die Unit-Datei nicht lesen.
services-file-unknown-hint = Zu diesem Dienst meldet systemd keine Datei.
services-file-other-hint = systemd meldet einen Dateizustand, den diese App noch nicht kennt.
# $verb is the action (Stop, Restart, Mask), $unit the unit.
services-ask-title = { $unit }: { $verb }?
# $unit names one service or several.
services-ask-why =
    { $count ->
        [one] Die laufende Sitzung braucht { $unit }. Ohne diesen Dienst können offene Programme beendet werden oder die Netzwerkverbindung abbrechen.
       *[other] Die laufende Sitzung braucht { $unit }. Ohne diese Dienste können offene Programme beendet werden oder die Netzwerkverbindung abbrechen.
    }
