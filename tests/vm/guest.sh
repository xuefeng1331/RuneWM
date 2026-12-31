#!/usr/bin/bash
# runs as root inside the virtual PC; everything it writes to lives in memory
export PATH=/run/bin:/usr/bin HOME=/run/home
mount -t tmpfs tmpfs /run; mount -t tmpfs tmpfs /tmp; mount -t tmpfs tmpfs /var; mkdir -p /run/bin /dev/shm /dev/pts /run/home /run/udev /run/user/0 /tmp/.X11-unix; chmod 1777 /tmp /tmp/.X11-unix; chmod 700 /run/user/0
# as if RuneWM was not installed, even if it is on this PC
[ -d /usr/share/xdg-desktop-portal/portals ] && mount -t tmpfs tmpfs /usr/share/xdg-desktop-portal/portals
mount -t tmpfs tmpfs /dev/shm; mount -t devpts devpts /dev/pts
exec >/dev/ttyS0 2>&1 </dev/null
# there is no systemd or session bus in here; these write down what they were asked
for n in systemctl dbus-update-activation-environment; do
  printf '#!/bin/sh\necho "%s $*" >> /run/asked\n[ "$2" = show-environment ] && cat /run/user-env 2>/dev/null\nexit 0\n' $n > /run/bin/$n; chmod +x /run/bin/$n
done
# what programs are told from now on, like the real one
printf '#!/bin/sh\necho "dbus-update-activation-environment $*" >> /run/asked\nshift; for n; do env | grep "^$n="; done > /run/user-env\n' > /run/bin/dbus-update-activation-environment
modprobe virtio_gpu; modprobe virtio_input
/usr/lib/systemd/systemd-udevd --daemon; udevadm trigger --action=add; udevadm settle -t 10
ls /dev/dri /dev/input; echo "== guest is up"
export XDG_RUNTIME_DIR=/run/user/0 XDG_STATE_HOME=/run/state XDG_CONFIG_HOME=/run/config LIBSEAT_BACKEND=seatd SEATD_VTBOUND=1 XDG_SEAT=seat0
mkdir -p /run/config/runewm; printf 'start =\n' > /run/config/runewm/config
seatd >/run/seatd.log 2>&1 & 
for i in 1 2 3 4 5 6 7 8 9 10; do [ -S /run/seatd.sock ] && break; sleep .1; done
# commands arrive on the second serial port, one per line; the end of each is marked
while read -r line; do eval "$line"; echo "<<done $?>>"; done < /dev/ttyS1 > /dev/ttyS1 2>&1
