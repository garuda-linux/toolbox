changes-title = Vorgemerkte Änderungen
# The count in the footer bar under the page. $count is how many.
changes-pill =
    { $count ->
        [one] { $count } Änderung vorgemerkt
       *[other] { $count } Änderungen vorgemerkt
    }
changes-running =
    { $count ->
        [one] { $count } Änderung wird übernommen
       *[other] { $count } Änderungen werden übernommen
    }
changes-review = Ansehen
changes-show-console = Konsole anzeigen
changes-open-console = Konsole anzeigen
changes-hide = Ausblenden
changes-together = Alles mit einem Passwort
changes-apply-all =
    { $count ->
        [one] Änderung übernehmen
       *[other] { $count } Änderungen übernehmen
    }
# The button that drops one change, named after it for screen readers.
changes-remove = „{ $change }“ verwerfen
# Asks first, hence the ellipsis.
changes-remove-all-ask =
    { $count ->
        [one] Verwerfen…
       *[other] Alle verwerfen…
    }
changes-remove-all = Alle verwerfen
changes-remove-all-question =
    { $count ->
        [one] Vorgemerkte Änderung verwerfen?
       *[other] Alle { $count } vorgemerkten Änderungen verwerfen?
    }
changes-apply = Übernehmen
# The question before a queue is applied that blocks what the session lives on or turns it off.
changes-ask-title = Benötigte Dienste ändern?
# The title of the question that removes every queued change.
changes-remove-all-title =
    { $count ->
        [one] Änderung verwerfen
       *[other] Alle Änderungen verwerfen
    }
changes-keep = Behalten
# Tag of a change whose last apply stopped before all its steps ended well.
change-unfinished = Nicht abgeschlossen
# Tag of a change whose last apply was cut off, as when the computer lost
# power. Nobody knows how far it came.
change-cut-off = Unterbrochen
# Tag of a change whose last apply stopped before the change was started.
change-not-run = Nicht ausgeführt
changes-wait-read = Übernehmen ist erst möglich, wenn das System eingelesen ist.
changes-wait-locks = Übernehmen ist erst möglich, wenn der Sperrstatus der Konten bekannt ist. Falls er nicht gelesen werden kann, steht das auf der Seite „Benutzer und Gruppen“.
changes-wait-aur = Übernehmen ist erst möglich, wenn die Paketliste des AUR eingelesen ist. Falls sie nicht gelesen werden kann, steht das auf der Seite „Pakete“.
changes-wait-orders = Übernehmen ist erst möglich, wenn alle Build-Reihenfolgen feststehen. { $reason }
changes-wait-order-unknown = Die Build-Reihenfolge für { $name } steht noch nicht fest.
changes-wait-reading = Vor dem Übernehmen wird noch die Build-Reihenfolge für { $names } ermittelt.
changes-cancel-apply = Abbrechen
changes-wait-running = Übernehmen ist erst möglich, wenn die laufenden Änderungen abgeschlossen sind.
# While a test, a log or an editor runs.
changes-wait-other-run = Übernehmen ist erst möglich, wenn der Vorgang in der Konsole abgeschlossen ist.
changes-wait-command = Übernehmen ist erst möglich, wenn garuda-toolbox queue apply im Terminal abgeschlossen ist.

changes-build-reading = Build-Reihenfolge wird ermittelt
changes-build-waiting = Build-Reihenfolge steht noch nicht fest
changes-build-ready =
    Zu bauen: { $bases }. { $count ->
        [one] Dazu wird ein Paket aus den Repositorys als Abhängigkeit installiert.
       *[other] Dazu werden { $count } Pakete aus den Repositorys als Abhängigkeiten installiert.
    }
changes-build-packages = Pakete
changes-old-path-password = Da paru das Passwort bei jedem Schritt abfragt, muss es unter Umständen mehrmals eingegeben werden.
changes-unread-accounts = Übernehmen ist nicht möglich, weil die Konten dieses Systems nicht gelesen werden konnten.
changes-unread-locks = Übernehmen ist nicht möglich, weil der Sperrstatus der Konten nicht gelesen werden konnte.
changes-unread-aur = Übernehmen ist nicht möglich, weil die Paketliste des AUR nicht gelesen werden konnte.
changes-unread-system = Übernehmen ist nicht möglich, weil die Dienste oder die installierten Pakete nicht gelesen werden konnten.
# Why a queued change was taken out of the queue, after its sentence.
changes-why-part-unread = Dieser Teil des Systems konnte nicht gelesen werden.
changes-why-part-missing = Auf diesem System fehlen die Voraussetzungen für diese Änderung.
changes-why-locale-unwanted = Die Sprache, zu der { $name } gehört, ist nicht mehr aktiviert.
changes-why-aur-gone = { $name } gibt es im AUR nicht mehr.
changes-why-unit-alias = { $name } ist nur ein anderer Name einer Unit. Die Unit unter ihrem eigenen Namen maskieren.
changes-why-unit-gone = Die Unit-Datei von { $name } gibt es nicht mehr.
changes-why-unit-type = Die App maskiert nur Dienste, Sockets und Timer.
changes-why-setting-gone = Die App bietet diese Einstellung nicht mehr oder nur noch in anderer Form an. Falls sie weiterhin gewünscht ist, die Einstellung erneut vornehmen.
changes-why-settings-unread = Die App konnte ihre Liste der Einstellungen nicht lesen und diese daher nicht prüfen. Das Paket garuda-toolbox neu installieren und die Einstellung danach erneut vornehmen.
# A queued system update after garuda-update was removed.
changes-update-with-pacman = Die Aktualisierung läuft jetzt über pacman, weil garuda-update nicht mehr installiert ist.

# $name is what the change is about.

change-account-lock = Konto { $name } sperren
change-account-unlock = Konto { $name } entsperren
change-clean-package-cache = Paket-Cache leeren
change-config-merge-discard = { $file } beibehalten und Sicherung { $copy } löschen
change-config-merge-keep = { $file } beibehalten und { $copy } löschen
change-config-merge-take = { $file } durch { $copy } ersetzen
change-config-merge-write = { $copy } in { $file } übernehmen
change-dkms-build = Modul { $module } für Kernel { $kernel } bauen
change-dns =
    { $name ->
        [cloudflare] Namen über Cloudflare auflösen
        [google] Namen über Google auflösen
        [quad9] Namen über Quad9 auflösen
       *[default] Namen über die Server des Netzwerks auflösen
    }
change-driver-allow = Treiber { $name } von der Blacklist nehmen
change-driver-blacklist = Treiber { $name } auf die Blacklist setzen
change-full-name-clear = Vollen Namen von { $name } entfernen
change-full-name-set = Vollen Namen von { $user } auf { $name } setzen
change-garuda-update-flag-on = { $name } in Garuda Update einschalten
change-garuda-update-flag-off = { $name } in Garuda Update ausschalten
change-group-add = Gruppe { $name } anlegen
change-group-join = { $user } zur Gruppe { $group } hinzufügen
change-group-leave = { $user } aus der Gruppe { $group } entfernen
change-group-remove = Gruppe { $name } entfernen
change-grub-background = { $name } als Hintergrund des Bootmenüs verwenden
change-grub-background-none = Hintergrund des Bootmenüs entfernen
change-grub-default = { $name } standardmäßig starten
change-grub-default-first = Standardmäßig den ersten Eintrag des Bootmenüs starten
change-grub-default-saved = Standardmäßig den zuletzt gewählten Eintrag starten
change-grub-os-prober-on = Nach anderen Betriebssystemen für das Bootmenü suchen
change-grub-os-prober-off = Nicht mehr nach anderen Betriebssystemen für das Bootmenü suchen
change-grub-parameters-add = Kernel zusätzlich mit { $name } starten
change-grub-parameters-change = Kernel zusätzlich mit { $added } und ohne { $removed } starten
change-grub-parameters-remove = Kernel ohne { $name } starten
change-sdboot-parameters-add = Kernel-Images zusätzlich mit { $name } bauen
change-sdboot-parameters-change = Kernel-Images zusätzlich mit { $added } und ohne { $removed } bauen
change-sdboot-parameters-remove = Kernel-Images ohne { $name } bauen
change-sdboot-plymouth-theme = Kernel-Images mit dem Splash-Screen-Theme { $name } bauen
change-grub-save-default-on = Zuletzt gewählten Eintrag im Bootmenü merken
change-grub-save-default-off = Zuletzt gewählten Eintrag im Bootmenü nicht mehr merken
change-grub-submenus-on = Ältere Kernel in einem Untermenü gruppieren
change-grub-submenus-off = Alle Kernel direkt im Bootmenü auflisten
change-grub-theme = GRUB-Theme { $name } verwenden
change-grub-theme-none = GRUB-Theme entfernen
change-grub-timeout =
    { $count ->
        [one] Bootmenü { $count } Sekunde lang anzeigen
       *[other] Bootmenü { $count } Sekunden lang anzeigen
    }
change-grub-timeout-key = Bootmenü zeigen, bis eine Taste gedrückt wird
change-grub-timeout-none = Den Standardeintrag ohne Wartezeit im Bootmenü starten
change-hblock-on = Werbe- und Trackerblocker einschalten (hBlock)
change-hblock-off = Werbe- und Trackerblocker ausschalten (hBlock)
change-home-folder = Home-Verzeichnis von { $user } nach { $folder } verschieben
change-home-folder-entry = Home-Verzeichnis von { $user } auf { $folder } setzen, ohne Dateien zu verschieben
change-loader-timeout =
    { $count ->
        [one] systemd-boot-Menü { $count } Sekunde lang anzeigen
       *[other] systemd-boot-Menü { $count } Sekunden lang anzeigen
    }
change-loader-timeout-menu =
    { $name ->
        [menu-force] systemd-boot-Menü zeigen, bis eine Taste gedrückt wird
       *[other] systemd-boot-Menü verbergen, außer wenn beim Start eine Taste gehalten wird
    }
change-loader-timeout-unset = Standard-Wartezeit von systemd-boot verwenden
change-loader-default = { $name } mit systemd-boot standardmäßig starten
change-loader-default-saved = Mit systemd-boot standardmäßig den zuletzt gewählten Eintrag starten
change-loader-default-unset = Standardmäßig den ersten Eintrag des systemd-boot-Menüs starten
change-loader-editor-on = Bearbeiten von systemd-boot-Einträgen beim Start erlauben
change-loader-editor-off = Bearbeiten von systemd-boot-Einträgen beim Start verbieten
change-loader-editor-unset = Für das Bearbeiten von Einträgen die Voreinstellung von systemd-boot verwenden
change-loader-auto-entries-on = Von systemd-boot gefundene Einträge im Bootmenü anzeigen
change-loader-auto-entries-off = Von systemd-boot gefundene Einträge nicht mehr im Bootmenü anzeigen
change-loader-auto-entries-unset = Für gefundene Einträge die Voreinstellung von systemd-boot verwenden
change-loader-auto-firmware-on = Eintrag für die Firmware-Einstellungen zum systemd-boot-Menü hinzufügen
change-loader-auto-firmware-off = Eintrag für die Firmware-Einstellungen aus dem systemd-boot-Menü entfernen
change-loader-auto-firmware-unset = Für den Firmware-Eintrag die Voreinstellung von systemd-boot verwenden
change-locale-enable = Sprache { $name } hinzufügen
change-locale-disable = Sprache { $name } entfernen
change-login-shell = Login-Shell von { $user } auf { $shell } ändern
change-package-install = { $name } installieren
change-package-remove = { $name } entfernen
change-aur-install = { $name } aus dem AUR bauen und installieren
change-plymouth-theme = Splash-Screen-Theme { $name } verwenden
change-refresh-keyring = Schlüsselbund aktualisieren
change-remove-database-lock = Sperre der Paketdatenbank entfernen
change-remove-orphans = Verwaiste Pakete entfernen
change-system-locale = { $name } als Systemsprache verwenden
change-unit-enable = { $name } beim Systemstart starten
change-unit-disable = { $name } nicht mehr beim Systemstart starten
change-unit-mask = Start von { $name } vollständig verhindern
change-unit-unmask = Start von { $name } wieder erlauben
change-upgrade-system = System aktualisieren
change-user-config-on = { $name } einschalten
change-user-config-off = { $name } ausschalten
change-user-remove-keep-home = Benutzer { $name } entfernen, Home-Verzeichnis behalten
change-user-remove-with-home = Benutzer { $name } samt Home-Verzeichnis entfernen
change-user-unit-enable = { $name } bei der Anmeldung starten
change-user-unit-disable = { $name } nicht mehr bei der Anmeldung starten
change-user-unit-mask = Start des Benutzerdienstes { $name } verhindern
change-user-unit-unmask = Start des Benutzerdienstes { $name } wieder erlauben
change-wifi-backend = { $name } als WLAN-Backend verwenden
changes-inhibit-why = Änderungen werden gerade übernommen

changes-unsaved-title = Vorgemerkte Änderungen werden nicht gespeichert
changes-unsaved-body = Weder HOME noch XDG_STATE_HOME enthält einen absoluten Pfad. Die vorgemerkten Änderungen können daher nicht gespeichert werden und gehen beim Beenden der App verloren. HOME auf das eigene Home-Verzeichnis setzen und Garuda Toolbox neu starten.
