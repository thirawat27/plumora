#!/bin/sh
# Makes the container in which it runs a system that starts in a virtual machine: the kernel, a person called plum, and
# a service that does what the machine is given. See package/Dockerfile and inside.sh.
set -eu
. /etc/os-release
{
case $ID in
debian | ubuntu)
    printf 'virtio_blk\next4\n' >> /etc/initramfs-tools/modules
    kernel=linux-image-generic
    [ "$ID" = ubuntu ] || kernel=linux-image-amd64
    apt-get --quiet=2 update
    if [ "$ID" = ubuntu ]; then
        # Its own Firefox is a snap, which needs the network at its first start. Mozilla has a real one.
        browser=firefox place=/etc/apt/keyrings/mozilla.asc
        curl --fail --silent --show-error --location --output $place https://packages.mozilla.org/apt/repo-signing-key.gpg
        echo "deb [signed-by=$place] https://packages.mozilla.org/apt mozilla main" > /etc/apt/sources.list.d/mozilla.list
        printf 'Package: *\nPin: origin packages.mozilla.org\nPin-Priority: 1000\n' > /etc/apt/preferences.d/mozilla
        apt-get --quiet=2 update
    else
        browser=firefox-esr
    fi
    DEBIAN_FRONTEND=noninteractive apt-get --quiet=2 --yes --no-install-recommends install $kernel $browser
    rm -rf /var/lib/apt/lists/*
    [ -n "$(ls /boot/initrd.img-* 2> /dev/null)" ] || update-initramfs -c -k all ;;
fedora)
    dnf --quiet install --assumeyes --setopt=install_weak_deps=False kernel-core kernel-modules-core kernel-modules
    dnf --quiet clean all ;;
arch)
    pacman -S --noconfirm --noprogressbar linux
    rm -rf /var/cache/pacman/pkg/*
    sed -i 's/^MODULES=.*/MODULES=(virtio_pci virtio_blk ext4)/; s/ autodetect//' /etc/mkinitcpio.conf ;;
esac
modules=$(ls /usr/lib/modules | sort -V | tail -n 1)
case $ID in
debian | ubuntu) cp "/boot/initrd.img-$modules" /machine/initrd ;;
fedora | opensuse-tumbleweed)
    dracut --quiet --force --no-hostonly --add-drivers "virtio_pci virtio_blk ext4" /machine/initrd "$modules"
    ;;
arch) mkinitcpio -k "$modules" -g /machine/initrd ;;
esac
for file in "/usr/lib/modules/$modules/vmlinuz" "/boot/vmlinuz-$modules"; do
    [ ! -e "$file" ] || cp "$file" /machine/vmlinuz
done
} > /tmp/prepare.log 2>&1 || { tail -n 40 /tmp/prepare.log >&2; exit 1; }
rm /tmp/prepare.log
chmod a+r /machine/vmlinuz /machine/initrd

useradd --create-home --shell /bin/bash plum
echo 'plum:plumora-test' | chpasswd
echo plumora > /etc/hostname 2> /dev/null || true
echo LANG=C.UTF-8 > /etc/locale.conf
: > /etc/fstab
systemctl mask systemd-networkd-wait-online.service NetworkManager-wait-online.service getty@tty1.service \
    serial-getty@ttyS0.service > /dev/null 2>&1 # which would cut off what is written there
[ "$ID" != fedora ] || systemctl enable --quiet dbus-broker.service

# The second disk is an archive with what is to be done.
cat > /etc/systemd/system/plumora-given.service <<'END'
[Unit]
Description=Does what the machine is given
After=multi-user.target systemd-logind.service

[Service]
Type=oneshot
StandardOutput=file:/dev/ttyS0
StandardError=file:/dev/ttyS0
ExecStart=/bin/sh -c 'mkdir -p /run/given && tar -xf /dev/vdb -C /run/given; sh /run/given/inside.sh || echo "inside.sh has failed"; poweroff --force'
END
# As after a login screen: a session of its own on the first console.
cat > /etc/systemd/system/plumora-login.service <<'END'
[Unit]
Description=Logs plum in

[Service]
User=plum
PAMName=login
WorkingDirectory=/home/plum
TTYPath=/dev/tty1
TTYReset=yes
TTYVTDisallocate=yes
StandardInput=tty-force
StandardOutput=file:/tmp/session.log
StandardError=inherit
Environment=XDG_SESSION_TYPE=wayland XDG_SESSION_CLASS=user XDG_SEAT=seat0 XDG_VTNR=1
ExecStart=/bin/bash -l -c 'exec $(sed -n "s/^Exec=//p" /usr/share/wayland-sessions/plumora.desktop)'
END
mkdir -p /etc/systemd/system/multi-user.target.wants
ln -s ../plumora-given.service /etc/systemd/system/multi-user.target.wants/
systemctl set-default multi-user.target > /dev/null 2>&1
