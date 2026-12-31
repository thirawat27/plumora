#!/bin/sh
# Gives a computer without a graphics card, such as one of GitHub, one that only exists in memory. Mesa draws for it
# with the processor. It is for Ubuntu, changes the system on which it runs, and is not needed on a computer with a card.
set -eu
if [ ! -e /dev/dri/renderD128 ]; then
    sudo apt-get update -qq
    sudo apt-get install -qq -y --no-install-recommends "linux-modules-extra-$(uname -r)" > /dev/null
    sudo modprobe vgem
fi
for _ in 1 2 3 4 5 6 7 8 9 10; do
    [ ! -e /dev/dri/renderD128 ] || break
    sleep 1
done
sudo chmod a+rw /dev/dri/*[0-9]
# Without it half of the tests would not run and nobody would know.
ls -l /dev/dri/renderD128
