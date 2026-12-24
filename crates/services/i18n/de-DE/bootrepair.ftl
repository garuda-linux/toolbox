# The Boot Repair page: reinstall the boot loader of an installed system or
# build its boot files again, from the live system. Which boot loader the
# system has shows only once it is mounted, so the texts name both.

page-boot-repair-subtitle = Bootloader oder Bootdateien eines Systems reparieren, das nicht mehr startet.
repair-asks-first = Vor jeder Reparatur erscheint eine Rückfrage mit der Partition und dem Datenträger, auf die geschrieben wird. GRUB-Systeme mit eigener /boot-Partition oder einer EFI-Systempartition außerhalb von /boot/efi lassen sich hier nicht reparieren.
repair-test-mode = Testmodus: Diese Seite ist für das Live-System gedacht und erscheint hier nur, weil Garuda Toolbox mit --boot-repair gestartet wurde. Datenträger des laufenden Systems bleiben unberührt.

repair-reading = Datenträger werden gelesen…
repair-failed = Datenträger konnten nicht gelesen werden
repair-failed-detail = Der Grund steht im Log. Mit „Neu einlesen“ erneut versuchen.
repair-missing = Die Boot-Reparatur ist auf diesem System nicht möglich
repair-missing-detail = Diese Programme fehlen: { $tools }. Nach der Installation „Neu einlesen“ wählen.
repair-none = Kein installiertes System gefunden
repair-none-detail = Kein Datenträger enthält eine Partition mit einem Linux-Dateisystem oder eine verschlüsselte Partition.
repair-hidden = Die Boot-Reparatur ist nur im Live-System verfügbar

repair-system = Installiertes System
repair-root = Root-Partition
repair-root-detail = Die Partition des Systems, das nicht startet. Aufgeführt sind alle Partitionen mit Linux-Dateisystem und alle verschlüsselten.
repair-firmware = Gestartet über
repair-uefi = UEFI
repair-bios = BIOS (Legacy)
repair-uefi-detail = Das Live-System wurde über UEFI gestartet, daher wird der Bootloader für UEFI installiert.
repair-bios-detail = Das Live-System läuft im Legacy-Modus, deshalb wird GRUB in den Bootsektor eines Datenträgers installiert. Für systemd-boot und jede UEFI-Installation muss das Live-System über UEFI gestartet werden.
repair-encryption = Verschlüsselung
repair-encryption-none = Nicht verschlüsselt
repair-encryption-locked = Verschlüsselt (LUKS), gesperrt
repair-encryption-unlocked = Verschlüsselt (LUKS), entsperrt
repair-locked-detail = Vor der Reparatur wird nach dem Passwort gefragt. Danach wird die Partition wieder gesperrt.
repair-disk = Datenträger
repair-layout = Speicherort des Systems
repair-layout-detail = Garuda wird in das Subvolumen @ installiert, eine Art Ordner im Btrfs-Dateisystem. Die oberste Ebene nur wählen, wenn das System ohne Subvolumen installiert wurde.
repair-layout-subvolume = Im Btrfs-Subvolumen @ (Standard bei Garuda)
repair-layout-plain = Auf der obersten Ebene des Dateisystems
# The same, short enough for the choice on the page.
repair-layout-subvolume-short = Im Subvolumen @ (Garuda-Standard)
repair-layout-plain-short = Auf der obersten Ebene
repair-in-use = Diese Partition kann von hier aus nicht repariert werden, weil das laufende System ihren Datenträger verwendet. Das Live-System von einem anderen Medium starten oder alle Partitionen dieses Datenträgers aushängen und danach „Neu einlesen“ wählen.

repair-work = Reparatur
repair-esp = EFI-Systempartition
repair-esp-detail = Der Bootloader wird auf diese Partition geschrieben. Bei systemd-boot liegen dort auch die Kernel-Images.
repair-target-disk = Datenträger für den Bootloader
repair-target-disk-detail = GRUB wird in die ersten Sektoren dieses Datenträgers geschrieben. Den Datenträger wählen, von dem der Computer startet.
repair-no-esp = Auf keinem freien Datenträger wurde eine EFI-Systempartition gefunden, daher kann kein Bootloader installiert werden. Das Bootmenü eines GRUB-Systems kann trotzdem neu erstellt werden.
repair-no-disk = Es wurde kein freier Datenträger gefunden, daher kann GRUB nicht installiert werden.
repair-reinstall = Bootloader neu installieren…
repair-regenerate = Bootdateien neu erstellen…

repair-running = Die Reparatur läuft. Die Ausgabe erscheint in der Konsole.
repair-succeeded = Die Reparatur wurde fehlerfrei abgeschlossen. Den Computer ohne das Live-Medium neu starten, um das installierte System zu testen.
repair-failed-run = Die Reparatur ist fehlgeschlagen. Alle Partitionen wurden wieder ausgehängt und gesperrt. Welcher Befehl fehlgeschlagen ist, steht in der Konsole.
repair-busy = Die Reparatur wurde nicht gestartet, weil noch eine andere Aufgabe lief. Erneut versuchen, sobald sie abgeschlossen ist.

# The confirm dialog.
repair-reinstall-title = Bootloader neu installieren?
repair-regenerate-title = Bootdateien neu erstellen?
repair-reinstall-confirm = Bootloader neu installieren
repair-regenerate-confirm = Bootdateien neu erstellen
# The labels of the dialog's list of what the repair writes where.
repair-fact-writes = Wird geschrieben
repair-fact-disk = Datenträger
repair-fact-system = System
repair-fact-layout = Speicherort
# What the list says the repair writes. $esp and $target are EFI system
# partitions.
repair-writes-regenerate = Das GRUB-Bootmenü /boot/grub/grub.cfg
repair-writes-regenerate-uefi = Das GRUB-Bootmenü /boot/grub/grub.cfg oder bei systemd-boot Initramfs und Kernel-Images auf { $esp }
repair-writes-uefi = Der Bootloader auf die EFI-Systempartition { $target }, danach die Bootdateien des Systems
repair-writes-bios = GRUB in die ersten Sektoren des Datenträgers, danach das Bootmenü /boot/grub/grub.cfg
# The one sentence below the list.
repair-then-regenerate = Sonst ändert sich nichts auf dem Datenträger. Ein System mit systemd-boot lässt sich nur reparieren, wenn das Live-System über UEFI gestartet wurde.
repair-then-regenerate-uefi = Sonst ändert sich nichts auf den Datenträgern.
repair-then-uefi = Der Bootloader wird in das Bootmenü der Firmware eingetragen, GRUB als „Garuda“ und systemd-boot als „Linux Boot Manager“.
repair-then-bios = GRUB ersetzt den bisherigen Bootloader. Ein System mit systemd-boot lässt sich so nicht reparieren.
repair-runs-now = Die Reparatur beginnt, sobald das Passwort eines Administrators eingegeben wurde. Alle Befehle erscheinen in der Konsole.
# In the question on an installed system, not on the live ISO.
repair-trust-disk = Garuda Toolbox läuft hier nicht auf der Live-ISO. Bei der Reparatur werden grub-install, mkinitcpio und bootctl aus dem gewählten System als root ausgeführt. Daher nur Datenträger reparieren, auf die niemand sonst schreiben konnte.
repair-encrypted = { $system } ist verschlüsselt. Für die Reparatur wird es entsperrt und danach wieder gesperrt. Das Passwort wird in keiner Datei von Garuda Toolbox gespeichert.
repair-passphrase = Passwort der verschlüsselten Partition

repair-refused-not-offered = Die Boot-Reparatur ist nur im Live-System verfügbar.
repair-refused-unavailable = Die Datenträger konnten nicht gelesen werden, daher kann nichts repariert werden.
repair-refused-unknown-system = Dieses System ist nicht mehr in der Liste. Die Datenträger neu einlesen.
repair-refused-in-use = Das laufende System verwendet diesen Datenträger, daher wird nichts darauf geschrieben.
repair-refused-unknown-target = Zuerst das Ziel für den Bootloader wählen.
repair-refused-empty = Das Passwort der verschlüsselten Partition eingeben.
repair-why-passphrase = Zum Fortfahren das Passwort eingeben.
repair-why-busy = Gerade läuft noch eine andere Aufgabe.
