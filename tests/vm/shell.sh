#!/usr/bin/bash
# commands arrive on the second serial port, one per line; the end of each is marked
export PATH=/usr/bin HOME=/root
stty -F /dev/ttyS1 raw -echo 2>/dev/null
echo "== guest is up" > /dev/ttyS0
while read -r line; do eval "$line"; echo "<<done $?>>"; done < /dev/ttyS1 > /dev/ttyS1 2>&1
