# The Packages page. Package names, descriptions, versions and file
# paths come from pacman's databases as they are.

packages-search = Pakete suchen
packages-loading = Paketlisten werden gelesen…
packages-unavailable = Keine Pakete verfügbar, weil die Paketdatenbanken von pacman nicht gelesen werden konnten.
packages-failed = Die Paketdatenbanken konnten nicht gelesen werden.
# $names lists the repositories by name, joined by commas.
packages-repositories-unread = Für diese Repositorys ist die Paketdatenbank beschädigt oder nicht vorhanden: { $names }. Ihre Pakete sind nicht aufgelistet. Mit „sudo pacman -Syyu“ im Terminal werden die Datenbanken neu heruntergeladen.

# Packages installed on purpose, without the dependencies that came along.
packages-filter-explicit = Ausdrücklich
packages-filter-installed = Installiert
packages-filter-updates = Updates
packages-filter-orphans = Verwaist
# Dependencies that installed packages only list as optional dependencies.
packages-filter-optional = Optional
packages-filter-all = Alle

# Closes the details beside the list.
packages-close = Details schließen
packages-none = Keine Pakete
packages-none-detail = Die Repositorys bieten keine an und es ist keines installiert.
packages-updates-loading = Updates werden gesucht…
packages-updates-failed = Die Suche nach Updates ist fehlgeschlagen.
packages-no-updates = Keine ausstehenden Updates
packages-no-updates-detail = Nach Updates wird auf der Startseite gesucht. Installierte Pakete, für die es eine neuere Version gibt, erscheinen dann hier.
packages-no-orphans = Keine verwaisten Pakete
packages-no-orphans-detail = Alle als Abhängigkeit installierten Pakete werden noch von anderen benötigt oder sind dort als optional aufgeführt.
packages-no-optional = Keine rein optionalen Abhängigkeiten
packages-no-optional-detail = Kein als Abhängigkeit installiertes Paket ist bei anderen Paketen nur als optional aufgeführt.
packages-nothing-matches-detail = Durchsucht werden die Namen und Beschreibungen im gewählten Filter.
# A chip picked a list without a match while the list of all packages has some. $filter is the chip's title, such as Installed, $search what the user typed.
packages-nothing-in-filter = Kein Paket unter { $filter } passt zu „{ $search }“
packages-nothing-in-filter-detail = Andere Pakete passen zur Suche.
packages-only-in-aur = Die Paketquellen haben keinen Treffer, das AUR schon.
packages-show-in-aur =
    { $count ->
        [one] Treffer im AUR anzeigen
       *[other] { $count } Treffer im AUR anzeigen
    }

# Why a click queued nothing.
packages-refused-not-offered = { $name } kann nicht installiert werden, weil kein eingerichtetes Repository das Paket anbietet.
packages-refused-unread = { $name } kann erst vorgemerkt werden, wenn die installierten Pakete eingelesen sind.
packages-refused-running-unknown = { $name } bleibt installiert. Der laufende Kernel gehört zu keinem installierten Paket, daher kann kein Kernel entfernt werden. Wurde dieser Kernel aktualisiert oder entfernt, zuerst den Computer neu starten.
packages-refused-conflicts = { $name } ist installiert und steht im Konflikt mit dem gewählten Paket. { $name } zuerst entfernen.
packages-refused-needs-conflicting = { $name } stehen miteinander im Konflikt. Das gewählte Paket benötigt das erste, das zweite bleibt aber installiert.
packages-refused-conflicts-queued = { $name } ist zur Installation vorgemerkt und steht im Konflikt mit dem gewählten Paket. { $name } zuerst zurücknehmen.
packages-refused-twice = { $name } ist bereits aus dem AUR oder aus einem Repository vorgemerkt. Zuerst diese Änderung zurücknehmen.
packages-refused-needs-leaving = Das gewählte Paket benötigt { $name }, das zum Entfernen vorgemerkt ist. Zuerst das Entfernen von { $name } zurücknehmen.
packages-refused-needed-by = { $name } ist zur Installation vorgemerkt und benötigt das Paket, das entfernt werden soll. { $name } zuerst zurücknehmen.
packages-refused-service-queued = { $name } ist zum Aktivieren vorgemerkt und gehört zu dem Paket, das entfernt werden soll. Zuerst die Änderung an { $name } zurücknehmen.
packages-refused-owner-leaving = Der Dienst gehört zu { $name }, das zum Entfernen vorgemerkt ist. Zuerst das Entfernen von { $name } zurücknehmen.
packages-refused-makes-room = { $name } ist zur Installation vorgemerkt und steht im Konflikt mit dem Paket, das behalten werden soll. Das Entfernen dieses Pakets bleibt daher vorgemerkt. { $name } zuerst zurücknehmen.
# A row button's name for screen readers: $action is the button, such as Install, $name the package.
packages-action-name = { $action }, { $name }

packages-install = Installieren
packages-remove = Entfernen
# The buttons that open a question.
packages-install-ask = Installieren…
packages-remove-ask = Entfernen…
packages-take-back = Zurücknehmen

packages-tag-dependency = Abhängigkeit
packages-tag-foreign = Fremdes Paket
# $first is the installed package that lists this one as an optional dependency.
packages-tag-optional-for = Optional für { $first }
# $first is the first installed package that lists this one as an optional dependency, $more how many others do.
packages-tag-optional-for-more =
    { $more ->
        [one] Optional für { $first } und ein weiteres
       *[other] Optional für { $first } und { $more } weitere
    }
# $names lists every installed package that lists this one as an optional dependency, joined by commas.
packages-tag-optional-for-all = Optional für { $names }
packages-installed = Installiert
# In place of a repository's name.
packages-no-repository = kein Repository
# The database of a repository could not be read, so it may offer the package.
packages-repository-unread = Repository unbekannt

packages-remove-title = { $package } entfernen?
packages-remove-confirm = Entfernen vormerken
# Installed packages need $package, so it cannot be removed.
packages-remove-needed-title = { $package } wird noch benötigt
packages-remove-required =
    { $count ->
        [one] Das Paket wird von 1 installierten Paket benötigt. Zuerst muss dieses entfernt werden:
       *[other] Das Paket wird von { $count } installierten Paketen benötigt. Zuerst müssen diese entfernt werden:
    }
packages-remove-alone = Es wird kein weiteres Paket entfernt.
packages-remove-along =
    { $count ->
        [one] Zusätzlich wird 1 Paket entfernt, das kein anderes benötigt:
       *[other] Zusätzlich werden { $count } Pakete entfernt, die kein anderes benötigt:
    }
packages-remove-note = Entfernt wird erst, wenn die vorgemerkten Änderungen übernommen werden.

# The -name texts are what screen readers say.
packages-back = Pakete
packages-back-name = Zurück zu den Paketen
# $package is the package the page was opened from.
packages-back-to = { $package }
packages-back-to-name = Zurück zu { $package }
packages-more = +{ $count } weitere
packages-more-name = { $count } weitere anzeigen
packages-libraries =
    { $count ->
        [one] +1 Bibliothek
       *[other] +{ $count } Bibliotheken
    }
packages-libraries-name =
    { $count ->
        [one] 1 Bibliothek anzeigen
       *[other] { $count } Bibliotheken anzeigen
    }
packages-details-loading = Paket wird eingelesen…
packages-details-failed = Das Paket konnte nicht gelesen werden.
packages-gone = { $package } steht in keiner Paketdatenbank mehr
packages-gone-detail = Es wurde entfernt oder ein Repository bietet es nicht mehr an.
packages-value-none = Keine

packages-info-repository = Repository
packages-info-installed-version = Installierte Version
packages-info-url = Website
packages-info-licenses = Lizenzen
packages-info-groups = Gruppen
packages-info-size = Installationsgröße
packages-info-date = Installationsdatum
packages-info-reason = Installationsgrund
packages-info-provides = Stellt bereit
packages-info-conflicts = Steht in Konflikt mit
packages-info-replaces = Ersetzt
packages-reason-explicit = Ausdrücklich installiert
packages-reason-dependency = Als Abhängigkeit installiert

packages-depends = Hängt ab von
packages-optional = Optionale Abhängigkeiten
packages-required-by = Benötigt von
# The count of installed files follows it, dimmed.
packages-files = Dateien
packages-copy-list = Liste kopieren
packages-files-copied = Die Dateiliste wurde in die Zwischenablage kopiert.
# What screen readers call the list of files.
packages-files-list = Installierte Dateien
packages-files-filter = Dateien filtern
packages-files-filter-clear = Filter leeren
packages-files-none = Keine Datei passt zu „{ $filter }“.

packages-history = Verlauf
packages-history-all = Alle anzeigen
packages-history-failed = Das pacman-Log konnte nicht gelesen werden.
packages-history-none = Keine Änderungen im neuesten Teil des pacman-Logs gefunden.
packages-history-installed = Installiert
packages-history-upgraded = Aktualisiert
packages-history-downgraded = Herabgestuft
packages-history-reinstalled = Erneut installiert
packages-history-removed = Entfernt

# Names, descriptions and versions come from the AUR's metadata dump.
packages-filter-aur = AUR
packages-aur-off = AUR-Pakete sind ausgeblendet.
packages-aur-off-settings = In den Einstellungen einblenden
packages-aur-loading = Die Paketliste des AUR wird eingelesen…
packages-aur-failed = Die Paketliste des AUR konnte nicht heruntergeladen werden. Der nächste Versuch erfolgt einen Tag später.
packages-aur-waiting = Die Paketliste des AUR liegt noch nicht vor. Der letzte Download ist fehlgeschlagen, der nächste Versuch erfolgt einen Tag danach.
# $date is the day the list was downloaded, such as 2025-01-10.
packages-aur-note = Stand: { $date }. AUR-Pakete sind Skripte der Community, die lokal gebaut werden.
# After the note when the last download of a newer list failed.
packages-aur-stale = Die Liste konnte nicht aktualisiert werden und ist vielleicht veraltet.
packages-tag-aur = AUR
packages-aur-out-of-date = Als veraltet markiert
packages-aur-builds = Vorgemerkt: bauen und installieren
packages-aur-votes =
    { $count ->
        [one] 1 Stimme
       *[other] { $count } Stimmen
    }

packages-aur-install-title = { $package } aus dem AUR bauen?
packages-aur-install-body = Das Paket wird aus einem Skript der Community lokal gebaut. paru zeigt das Build-Skript vorher in der Konsole.
packages-aur-install-body-split = Das Paket wird aus einem Skript der Community lokal gebaut. Die Konsole zeigt die Build-Dateien vor dem Bauen und Installieren zur Prüfung.
packages-aur-queue-build = Build vormerken

packages-aur-maintainer = Betreuer
packages-aur-orphaned = Keiner (verwaist)
packages-aur-votes-label = Stimmen
packages-aur-popularity = Beliebtheit
packages-aur-submitted = Eingereicht
packages-aur-updated = Zuletzt geändert
packages-aur-out-of-date-since = Veraltet seit
packages-aur-page = AUR-Seite
packages-aur-make-depends = Build-Abhängigkeiten
