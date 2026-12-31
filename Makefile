# make, then sudo make install. PREFIX is where it goes, DESTDIR is for people who build packages.
PREFIX ?= /usr
D = $(DESTDIR)$(PREFIX)
SHARE = share/runewm

all:
	cargo build --release --locked

install:
	install -Dm755 target/release/runewm $(D)/bin/runewm
	install -Dm644 data/runewm.desktop $(D)/share/wayland-sessions/runewm.desktop
	install -Dm644 data/runewm.portal $(D)/share/xdg-desktop-portal/portals/runewm.portal
	install -Dm644 data/runewm-portals.conf $(D)/share/xdg-desktop-portal/runewm-portals.conf
	install -Dm644 data/pam/runewm $(DESTDIR)/etc/pam.d/runewm
	install -Dm644 data/icon.png $(D)/share/icons/hicolor/512x512/apps/runewm.png
	install -Dm644 data/logo.txt $(D)/$(SHARE)/logo.txt
	install -Dm644 data/logo.ansi $(D)/$(SHARE)/logo.ansi
	install -Dm644 LICENSE $(D)/share/licenses/runewm/LICENSE

uninstall:
	rm -f $(D)/bin/runewm $(D)/share/wayland-sessions/runewm.desktop $(D)/share/xdg-desktop-portal/portals/runewm.portal \
		$(D)/share/xdg-desktop-portal/runewm-portals.conf $(D)/share/icons/hicolor/512x512/apps/runewm.png
	rm -f $(DESTDIR)/etc/pam.d/runewm
	rm -rf $(D)/$(SHARE) $(D)/share/licenses/runewm

.PHONY: all install uninstall
