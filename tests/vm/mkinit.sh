#!/bin/bash
# mkinit.sh <folder> <image>: a tiny start-up image. It mounts the PC's own files read-only and hands over to guest.sh.
set -e
# the kernel that will start, which after an update is not the one that is running
K=$(file -bL "$(echo /boot/vmlinuz-* | cut -d' ' -f1)" | grep -oP 'version \K\S+')
D=$1; OUT=$2;  rm -rf "$D"; mkdir -p "$D"/{usr/bin,usr/lib,proc,sys,dev,new,mods}; ln -s usr/bin "$D/bin"; ln -s usr/lib "$D/lib"; ln -s usr/lib "$D/lib64"; ln -s bin "$D/usr/sbin"; ln -s usr/bin "$D/sbin"
for b in bash mount kmod switch_root mkdir; do cp -L /usr/bin/$b "$D/usr/bin/"; ldd /usr/bin/$b | grep -oE '/[^ ]+\.so[^ ]*' | while read -r l; do cp -Ln "$l" "$D/usr/lib/" 2>/dev/null || true; done; done
ln -s kmod "$D/usr/bin/insmod"
n=0; for m in 9p 9pnet_virtio; do modprobe -S "$K" --show-depends $m | awk '{print $2}'; done | awk '!s[$0]++' | while read -r f; do n=$((n+1)); zstd -dqc "$f" > "$D/mods/$(printf %02d $n)-$(basename "${f%.zst}")"; done
cat > "$D/init" <<'I'
#!/bin/bash
mount -t proc proc /proc; mount -t sysfs sys /sys; mount -t devtmpfs dev /dev
for m in /mods/*.ko; do insmod $m; done
mount -t 9p -o trans=virtio,version=9p2000.L,ro,cache=loose,msize=512000 root /new || exec bash
mount --move /dev /new/dev; mount --move /proc /new/proc; mount --move /sys /new/sys
exec switch_root /new /usr/bin/bash GUEST
I
sed -i "s#GUEST#$(dirname "$(realpath "$0")")/guest.sh#" "$D/init"; chmod +x "$D/init"
(cd "$D"; find . -print0 | cpio -0 -o -H newc --quiet) > "$OUT"
