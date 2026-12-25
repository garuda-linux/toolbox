page-locales-subtitle = Verfügbare Sprachen, Zahlen- und Datumsformate sowie Übersetzungen für die installierten Programme.
locales-tabs = Reiter der Sprachen-Seite
locales-tab-locales = Locales
locales-tab-packs = Sprachpakete

locales-search = Locales und Pakete durchsuchen
locales-search-hint = Suchen
locales-filter-utf8 = Nur UTF-8
locales-filter-enabled = Nur aktivierte
locales-list = Locales
locales-reading = Locales werden eingelesen…
locales-none = Keine passende Locale
locales-none-detail = Die Suche umfasst Namen von Sprachen, Ländern, Locales und Zeichensätzen.
# Both picked filters, for $filter in the next two texts.
locales-filter-both = { $first }, { $second }
# $filter is the names of the picked filters, $search what was typed.
locales-no-match-in-filter = Kein Treffer für „{ $search }“ (Filter: { $filter })
locales-none-in-filter = Keine passende Locale (Filter: { $filter })
locales-none-in-filter-detail = Die Liste aller Locales enthält weitere.
locales-show-all = Alle Locales anzeigen
locales-unavailable = Locales sind auf diesem System nicht verfügbar
locales-unavailable-detail = Auf diesem System werden die Locales nicht aus /etc/locale.gen erzeugt.
locales-unread = Die Locales konnten nicht gelesen werden
locales-unread-detail = { $path } konnte nicht gelesen werden, daher sind die Locales dieses Systems nicht bekannt.
locales-enabled = Aktiviert
locales-disabled = Deaktiviert
locales-title-territory = { $language } ({ $territory })
locales-detail = { $code } ({ $charset })
locales-detail-system = { $code } ({ $charset }), Systemsprache
locales-detail-code = { $code }
locales-detail-code-system = { $code }, Systemsprache

locales-system = Systemsprache
locales-system-detail = Die Systemsprache gilt ab der nächsten Anmeldung. Zur Auswahl stehen nur Locales, die in der Liste unten aktiviert sind.
locales-system-unset = Nicht gesetzt
locales-system-unread = Nicht lesbar
locales-system-choice = { $language }, { $code }
locales-system-choice-territory = { $language } ({ $territory }), { $code }

# Why a click was not queued.
locales-refused-system-locale = { $name } ist die Systemsprache. Vor dem Deaktivieren eine andere Systemsprache wählen.
# $variables lists the LC_* settings that use the locale, such as "LC_TIME, LC_PAPER".
locales-refused-category = { $name } wird in /etc/locale.conf für { $variables } verwendet. Vor dem Deaktivieren dort eine andere Locale eintragen.
locales-refused-last-locale = Mindestens eine Locale muss aktiviert bleiben.
locales-refused-not-enabled = { $name } ist nicht aktiviert. Die Locale zuerst aktivieren.
locales-refused-system-unread = { $name } kann nicht geändert werden, weil /etc/locale.conf nicht gelesen werden konnte. Daher ist nicht bekannt, welche Locales das System verwendet.
locales-refused-pack-not-listed = { $name } gehört nicht mehr zu den Sprachpaketen der aktivierten Locales, daher wurde nichts vorgemerkt.

locales-packs-intro =
    Sprachpakete für die aktivierten Locales und installierten Programme. { $count ->
        [one] Ein Paket ist nicht installiert.
       *[other] { $count } Pakete sind nicht installiert.
    }
locales-packs-intro-plain = Sprachpakete für die aktivierten Locales und installierten Programme.
locales-packs-add-missing = Alle fehlenden vormerken
locales-packs-sort = Sprachpakete sortieren
locales-packs-sort-package = Paket
locales-packs-sort-program = Programm
locales-packs-sort-language = Sprache
locales-packs-sort-selected = Ausgewählte zuerst
locales-packs-list = Sprachpakete
locales-packs-reading = Sprachpakete werden eingelesen…
locales-packs-none = Keine Sprachpakete gefunden
locales-packs-none-detail = Kein installiertes Programm hat ein Sprachpaket für eine aktivierte Locale.
locales-packs-no-match = Kein passendes Sprachpaket
locales-packs-no-match-detail = Die Suche umfasst Namen von Paketen, Programmen, Sprachen und Ländern.
locales-packs-unavailable = Sprachpakete sind auf diesem System nicht verfügbar
locales-packs-unavailable-detail = Die Paketdatenbanken von pacman konnten nicht gelesen werden.
locales-pack-installed = Installiert
locales-pack-missing = Nicht installiert
locales-pack-detail = Für { $base }: { $locale }
