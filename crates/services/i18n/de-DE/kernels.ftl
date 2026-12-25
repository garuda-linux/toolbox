kernels-subtitle = Kernel installieren und entfernen. Ein neuer Kernel steht nach dem nächsten Neustart im Bootmenü.
# $release is what `uname -r` prints.
kernels-running-release = Laufender Kernel: { $release }
kernels-reading = Kernel werden eingelesen…
kernels-unavailable = Keine Kernel verfügbar. Die Paketdatenbanken von pacman konnten nicht gelesen werden.
kernels-none = In den Repositorys wurden keine Kernel gefunden. Die Paketdatenbanken auf der Seite „Wartung“ aktualisieren.

kernels-installed = Installiert
kernels-available = Verfügbar
kernels-count =
    { $count ->
        [one] 1 Kernel
       *[other] { $count } Kernel
    }

kernels-running = Läuft
kernels-default = Standard
# $version and $repo name what the repository offers.
kernels-version = { $version } aus { $repo }
kernels-version-local = { $version }, nicht in den Repositorys
kernels-version-installed = installiert: { $installed }
kernels-running-note = Dieser Kernel läuft gerade und bleibt deshalb installiert. Zum Entfernen mit einem anderen Kernel neu starten.

kernels-headers-missing = Header fehlen
kernels-headers-queued = Vorgemerkt: Header installieren
kernels-queued-with-headers = Vorgemerkt: mit Headern installieren
kernels-queue-headers = Header vormerken
kernels-unqueue-headers = Header nicht installieren
kernels-modules = DKMS-Module

# $module and $version name one DKMS module.
kernels-module-installed = { $module } { $version }: installiert
kernels-module-built = { $module } { $version }: gebaut, nicht installiert
kernels-module-broken = { $module } { $version }: defekt
kernels-module-missing = { $module } { $version }: fehlt
kernels-module-queued = Vorgemerkt: { $module } { $version } bauen
kernels-queue-builds = Modul-Builds vormerken
kernels-unqueue-builds = Module nicht bauen

kernels-dkms-loading = DKMS-Module werden abgefragt…
kernels-dkms-unavailable = DKMS ist nicht installiert, daher gibt es keine Treibermodule zu bauen.
kernels-dkms-failed = dkms konnte die Module nicht auflisten.
kernels-dkms-ok = Für alle Kernel mit Headern sind die DKMS-Module gebaut.
kernels-headers-banner =
    { $count ->
        [one] Einem Kernel fehlen die Header, daher kann DKMS keine Module für ihn bauen.
       *[other] { $count } Kerneln fehlen die Header, daher kann DKMS keine Module für sie bauen.
    }
kernels-builds-banner =
    { $count ->
        [one] Ein DKMS-Modul wurde nicht gebaut. DKMS baut für jeden Kernel zusätzliche Treiber, etwa für NVIDIA oder VirtualBox.
       *[other] { $count } DKMS-Module wurden nicht gebaut. DKMS baut für jeden Kernel zusätzliche Treiber, etwa für NVIDIA oder VirtualBox.
    }
# $name is the kernel whose removal is queued. GRUB_DEFAULT is the setting in /etc/default/grub and stays as written.
kernels-default-removed = { $name } ist der Standardeintrag im Bootmenü. Sobald er entfernt ist, startet GRUB den ersten Eintrag.
kernels-queue-all-headers = Alle Header vormerken
kernels-queue-all-builds = Alle Builds vormerken

# Why a click was not queued. $name is the kernel's package name.
kernels-refusal-running = { $name } ist der laufende Kernel und bleibt deshalb installiert.
kernels-refusal-running-unknown = Der laufende Kernel gehört zu keinem installierten Paket, daher kann kein Kernel entfernt werden. Wurde dieser Kernel aktualisiert oder entfernt, zuerst den Computer neu starten.
kernels-refusal-last-kernel = { $name } ist der letzte installierte Kernel. Vor dem Entfernen einen anderen Kernel installieren.
kernels-refusal-default-queued = Der Booteintrag von { $name } ist als Standard vorgemerkt. Zuerst diese Änderung zurücknehmen oder in den Startoptionen einen anderen Standardeintrag wählen.

# The link that opens Boot options with a kernel offered as the default.
kernels-set-default = Als Standard festlegen…
kernels-set-default-name = { $kernel } als Standardeintrag im Bootmenü festlegen
kernels-version-note = { $version } · { $note }
