# Why a setup builds an AUR package through paru's own way. $reason is one
# of the aur-route texts below.
aur-old-path = Garuda Toolbox kann dieses Paket nicht selbst bauen, daher übernimmt paru den Build. { $reason }

aur-route-no-account = Für das Konto gibt es keinen Eintrag in /etc/passwd, wie es bei systemd-homed oder LDAP üblich ist.
aur-route-system-account = Für Systemkonten (Benutzer-ID unter 1000) baut Garuda Toolbox keine Pakete.
aur-route-linked = Das Home-Verzeichnis oder ~/.cache ist ein symbolischer Link, oder es fehlt ein Ordner, der zum Bauen nötig ist.
aur-route-shared = Andere Benutzer haben Schreibrechte für einen Ordner, der zum Bauen verwendet wird.
aur-route-through-sudo = Auf der Befehlszeile wird das Passwort über sudo abgefragt, Garuda Toolbox kann Pakete aber nur mit einer Anmeldung über polkit selbst bauen.
aur-route-other = Der Build-Ordner konnte nicht geprüft werden.

# Why a queued AUR build has no build order yet. $name is the package.
aur-order-unread = Die Build-Reihenfolge für { $name } konnte nicht mit paru ermittelt werden.
aur-order-route = Die Build-Reihenfolge für { $name } konnte nicht ermittelt werden, weil sich der Build-Ordner nicht verwenden lässt.
aur-order-missing = Für { $name } gibt es keine Build-Reihenfolge, weil das Paket oder eine seiner Abhängigkeiten nicht im AUR ist.
aur-order-not-named = Für { $name } gibt es keine Build-Reihenfolge, weil paru das Paket nicht aus dem AUR baut.
# A queued AUR build left the queue. $name is the package.
aur-dropped = { $name } ist nicht mehr vorgemerkt, weil das Paket oder eine seiner Abhängigkeiten nicht im AUR ist.
