#!/usr/bin/bash
# The first program of a virtual PC with a real systemd. Every file can be changed, but only in memory. It has people of its own
# (the password is "runes"), none of this PC's services, and RuneWM with its login screen as if they were installed.
export PATH=/usr/bin
# it replaces the accounts, so it refuses to do anything where it isn't the first program of that virtual PC
[ $$ = 1 ] && grep -qw runewm.systemd /proc/cmdline || { echo "only for the virtual PC of the tests"; exit 1; }
exec >/dev/ttyS0 2>&1 </dev/null
ROOT=$(cd "$(dirname "$0")/../.."; pwd); BIN=$(grep -oP 'runewm.bin=\K\S+' /proc/cmdline)
for d in /run /tmp /var /etc/systemd/system /etc/systemd/user; do mount -t tmpfs tmpfs $d; done
chmod 1777 /tmp; mkdir -p /var/{lib,log,cache,tmp,spool}; : > /etc/fstab; systemd-id128 new > /etc/machine-id; echo runes > /etc/hostname
H=$(openssl passwd -6 runes)
{ grep -E '^(root|nobody|dbus|polkitd|rtkit|systemd-[a-z]*):' /etc/passwd; echo 'tess:x:1000:1000:Tess Ter:/home/tess:/bin/bash'; echo 'ann:x:1001:1001::/home/ann:/bin/bash'; } > /run/p
{ grep -vE '^[^:]*:[^:]*:1[0-9]{3}:' /etc/group | sed 's/:[^:]*$/:/'; echo tess:x:1000:; echo ann:x:1001:; } > /run/g
rm -f /etc/shadow /etc/gshadow /etc/passwd /etc/group; cat /run/p > /etc/passwd; cat /run/g > /etc/group
{ sed -nE 's/^([^:]*):.*/\1:!*:19000::::::/p' /run/p | grep -vE '^(tess|ann|root):'; for n in root tess ann; do echo "$n:$H:19000::::::"; done; } > /etc/shadow; chmod 600 /etc/shadow
# what `make install` would do
install -m755 $BIN/runewm $BIN/runewm-login /usr/bin/
install -m644 $ROOT/data/login/org.runewm.login.policy /usr/share/polkit-1/actions/
install -m644 $ROOT/data/pam/* /etc/pam.d/; install -m644 $ROOT/data/runewm.desktop /usr/share/wayland-sessions/
install -m644 $ROOT/data/login/runewm-login.service /etc/systemd/system/; install -Dm644 $ROOT/data/login/sysusers.conf /usr/lib/sysusers.d/runewm-login.conf
systemd-sysusers /usr/lib/sysusers.d/runewm-login.conf
install -Dm644 $ROOT/data/runewm.portal -t /usr/share/xdg-desktop-portal/portals; install -m644 $ROOT/data/runewm-portals.conf /usr/share/xdg-desktop-portal/
rm -f /usr/share/wayland-sessions/hyprland*
printf '[Desktop Entry]\nName=Broken\nExec=/usr/bin/false\n' > /usr/share/wayland-sessions/broken.desktop
install -m755 $ROOT/tests/vm/shell.sh /usr/bin/vm-shell
mkdir -p /etc/systemd/system/multi-user.target.wants
ln -s runewm-login.service /etc/systemd/system/display-manager.service
printf '[Unit]\nDefaultDependencies=no\nAfter=basic.target\n[Service]\nExecStart=/usr/bin/bash %s\nStandardInput=null\nKillMode=process\n' /usr/bin/vm-shell > /etc/systemd/system/shell.service
ln -s ../shell.service /etc/systemd/system/multi-user.target.wants/
# nothing in here needs these
for s in serial-getty@ttyS0 systemd-networkd systemd-resolved ldconfig systemd-update-done systemd-journal-catalog-update systemd-hwdb-update; do ln -s /dev/null /etc/systemd/system/$s.service; done
# a lid counts from the start, and with any monitor
mkdir -p /etc/systemd/logind.conf.d; printf '[Login]\nHoldoffTimeoutSec=0\nHandleLidSwitchDocked=suspend\n' > /etc/systemd/logind.conf.d/lid.conf
# last, as everything above came from there
mount -t tmpfs tmpfs /home
for n in tess ann; do mkdir -m 700 /home/$n; chown $n: /home/$n; done
cd /; exec /usr/lib/systemd/systemd
