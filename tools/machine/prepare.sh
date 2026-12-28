#!/bin/sh
# Makes the container in which this runs a system that starts in a virtual machine, with the package of Plumora:
# prepare.sh <package> [the script that runs in it, inside.sh or steady.sh]. A person called plum is logged in at once,
# as after a login screen. See run.py beside this.
set -eu
package=$(readlink -f "$1") script=${2:-inside.sh} here=$(cd "$(dirname "$0")" && pwd)
export DEBIAN_FRONTEND=noninteractive
exec 3>&1 > /tmp/prepare.log 2>&1
trap '[ $? = 0 ] || tail -n 40 /tmp/prepare.log >&3' EXIT
. /etc/os-release
case " $ID ${ID_LIKE:-} " in
*" debian "*)
    apt-get --quiet=2 update
    apt-get --quiet=2 --yes --no-install-recommends install linux-image-generic initramfs-tools systemd-sysv udev \
        libpam-systemd dbus-user-session locales xfce4-taskmanager mousepad "$package"
    # steady.sh shows signs of programs with them. It runs only here, the desktop is the same everywhere.
    [ "$script" != steady.sh ] || apt-get --quiet=2 --yes --no-install-recommends install python3-dbus python3-gi
    echo "virtio_blk
ext4" >> /etc/initramfs-tools/modules
    update-initramfs -c -k all ;;
*" arch "*)
    # The container leaves the names of days and months in other languages away.
    sed -i '/^NoExtract/d' /etc/pacman.conf
    pacman -Syu --noconfirm --noprogressbar linux mkinitcpio xfce4-taskmanager mousepad
    pacman -S --noconfirm --noprogressbar glibc
    pacman -U --noconfirm --noprogressbar "$package"
    sed -i 's/^MODULES=.*/MODULES=(virtio_pci virtio_blk ext4)/; s/ autodetect//' /etc/mkinitcpio.conf
    mkinitcpio -k "$(ls /usr/lib/modules | head -n 1)" -g /boot/initramfs-test.img
    [ -e /boot/vmlinuz-linux ] || cp /usr/lib/modules/*/vmlinuz /boot/vmlinuz-linux ;;
*" fedora "*)
    dnf --quiet --assumeyes --setopt=install_weak_deps=False install kernel-core kernel-modules dracut systemd-udev \
        systemd-pam xfce4-taskmanager mousepad glibc-langpack-en glibc-langpack-th procps-ng "$package" ;;
*" suse "*)
    for pause in 15 45 90; do zypper --quiet --non-interactive --gpg-auto-import-keys refresh && break; sleep $pause; done
    zypper --quiet --non-interactive install --allow-unsigned-rpm --no-recommends kernel-default dracut systemd udev \
        xfce4-taskmanager mousepad glibc-locale procps "$package" ;;
esac
mkdir -p /machine
if command -v dracut >/dev/null && [ ! -e /boot/initramfs-test.img ] && ! command -v update-initramfs >/dev/null; then
    modules=$(ls /usr/lib/modules | head -n 1)
    dracut --quiet --force --no-hostonly --add-drivers "virtio_pci virtio_blk ext4" /machine/initrd "$modules" || exit 1
    cp "$(ls /usr/lib/modules/"$modules"/vmlinuz /boot/vmlinuz-"$modules" 2>/dev/null | head -n 1)" /machine/vmlinuz
else
    cp "$(ls /boot/initramfs-test.img /boot/initrd.img-* 2>/dev/null | head -n 1)" /machine/initrd
    cp "$(ls /boot/vmlinuz-* | head -n 1)" /machine/vmlinuz
fi

useradd --create-home --shell /bin/bash plum
echo 'plum:plumora-test' | chpasswd
echo plumora > /etc/hostname
echo LANG=en_US.UTF-8 > /etc/locale.conf
if command -v locale-gen >/dev/null; then
    printf 'en_US.UTF-8 UTF-8\nth_TH.UTF-8 UTF-8\n' > /etc/locale.gen
    locale-gen >/dev/null
fi
mkdir -p /etc/systemd/system/getty@tty1.service.d
cat > /etc/systemd/system/getty@tty1.service.d/plumora.conf <<'END'
[Service]
ExecStart=
ExecStart=-/sbin/agetty --autologin plum --noclear %I linux
END
# As a login screen does it: a session on the first seat, and then the program of the session.
# shellcheck disable=SC2016
echo '[ "$(tty)" != /dev/tty1 ] || exec plumora-session >> /home/plum/session.log 2>&1' > /home/plum/.bash_profile
chown plum /home/plum/.bash_profile
install -m 755 "$here/$script" /usr/local/sbin/plumora-test
cat > /etc/systemd/system/plumora-test.service <<'END'
[Unit]
After=getty@tty1.service
[Service]
Type=oneshot
ExecStart=/usr/local/sbin/plumora-test
StandardOutput=tty
StandardError=tty
TTYPath=/dev/ttyS0
TimeoutStartSec=15min
[Install]
WantedBy=multi-user.target
END
systemctl enable plumora-test.service getty@tty1.service 2>/dev/null
systemctl set-default multi-user.target 2>/dev/null
ln -sf /dev/null /etc/systemd/system/systemd-firstboot.service
ln -sf /dev/null /etc/systemd/system/serial-getty@ttyS0.service
echo "ready: $PRETTY_NAME" >&3
