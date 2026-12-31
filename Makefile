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
	# the login screen is only put there; `runewm-login use` is what makes the computer start with it
	install -Dm755 target/release/runewm-login $(D)/bin/runewm-login
	install -Dm644 data/pam/runewm-login $(DESTDIR)/etc/pam.d/runewm-login
	install -Dm644 data/pam/runewm-login-auto $(DESTDIR)/etc/pam.d/runewm-login-auto
	install -Dm644 data/pam/runewm-login-greeter $(DESTDIR)/etc/pam.d/runewm-login-greeter
	install -Dm644 data/login/runewm-login.service $(D)/lib/systemd/system/runewm-login.service
	sed -i "s|/usr/bin/|$(PREFIX)/bin/|" $(D)/lib/systemd/system/runewm-login.service
	install -Dm644 data/login/sysusers.conf $(D)/lib/sysusers.d/runewm-login.conf
	install -Dm644 data/login/org.runewm.login.policy $(D)/share/polkit-1/actions/org.runewm.login.policy
	sed -i "s|/usr/bin/|$(PREFIX)/bin/|" $(D)/share/polkit-1/actions/org.runewm.login.policy
	install -Dm644 data/icon.png $(D)/share/icons/hicolor/512x512/apps/runewm.png
	install -Dm644 data/logo.txt $(D)/$(SHARE)/logo.txt
	install -Dm644 data/logo.ansi $(D)/$(SHARE)/logo.ansi
	install -Dm644 LICENSE $(D)/share/licenses/runewm/LICENSE
	install -Dm644 data/fonts/OFL.txt $(D)/share/licenses/runewm/OFL.txt

uninstall:
	rm -f $(D)/bin/runewm $(D)/share/wayland-sessions/runewm.desktop $(D)/share/xdg-desktop-portal/portals/runewm.portal \
		$(D)/share/xdg-desktop-portal/runewm-portals.conf $(D)/share/icons/hicolor/512x512/apps/runewm.png
	@if [ -z "$(DESTDIR)" ] && readlink /etc/systemd/system/display-manager.service | grep -q runewm-login; then \
		echo "This computer still starts with RuneWM's login screen. Do this first: sudo runewm-login leave"; exit 1; fi
	rm -f $(DESTDIR)/etc/pam.d/runewm $(DESTDIR)/etc/pam.d/runewm-login $(DESTDIR)/etc/pam.d/runewm-login-auto $(DESTDIR)/etc/pam.d/runewm-login-greeter
	rm -f $(D)/bin/runewm-login $(D)/lib/systemd/system/runewm-login.service $(D)/lib/sysusers.d/runewm-login.conf \
		$(D)/share/polkit-1/actions/org.runewm.login.policy
	rm -rf $(D)/$(SHARE) $(D)/share/licenses/runewm

.PHONY: all install uninstall
