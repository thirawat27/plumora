# package/make calls this with the files that package/collect has put together.
Name: plumora
Version: %{number}
Release: 1.%{place}
Summary: Plumora, a calm desktop with settings in one place
License: GPL-3.0-only
URL: https://github.com/thirawat27/plumora

# The programs are finished: nothing is stripped, compiled or compressed again.
%global debug_package %{nil}
%global __os_install_post %{nil}
%global _build_id_links none
# The newer libraries of our labwc are for itself alone.
%global __provides_exclude_from ^/usr/lib/plumora/.*$
%global __requires_exclude ^(%{private})\\.so.*$

# As files, because their packages have other names on each distribution.
Requires: /usr/bin/dbus-update-activation-environment /usr/bin/dconf /usr/bin/fc-cache
Requires: /usr/bin/foot /usr/bin/grim /usr/bin/gsettings /usr/bin/gtklock /usr/bin/labwc
Requires: /usr/bin/mako /usr/bin/notify-send /usr/bin/pgrep /usr/bin/pkexec /usr/bin/pw-play /usr/bin/rsvg-convert
Requires: /usr/bin/pw-cat /usr/bin/pw-cli /usr/bin/pw-dump /usr/bin/pw-metadata /usr/bin/pw-record
Requires: /usr/bin/setpriv /usr/bin/slurp /usr/bin/swayidle /usr/bin/thunar /usr/bin/wl-copy /usr/bin/wlopm
Requires: /usr/bin/wlr-randr /usr/bin/wpctl /usr/bin/wtype /usr/bin/xdg-open /usr/bin/xdg-user-dirs-update
Requires: /usr/bin/gzip /usr/bin/xfconf-query /usr/bin/zenity /usr/bin/Xwayland
# gawk by its name: for /usr/bin/awk zypper can take that of BusyBox, and nothing of KDE goes in beside it.
Requires: gawk gsettings-desktop-schemas mate-polkit papirus-icon-theme pipewire-pulseaudio xdg-desktop-portal-gtk
Requires: xdg-desktop-portal-wlr xkeyboard-config
# These are loaded while it runs, so rpm does not see them.
Requires: libEGL.so.1()(64bit) libvulkan.so.1()(64bit) libwayland-client.so.0()(64bit) libxkbcommon.so.0()(64bit)
Requires: libpam.so.0()(64bit)
%if 0%{?suse_version}
# The letters of the languages that Plumora speaks.
Requires: google-noto-sans-arabic-fonts google-noto-sans-armenian-fonts google-noto-sans-bengali-fonts
Requires: google-noto-sans-devanagari-fonts google-noto-sans-georgian-fonts google-noto-sans-gujarati-fonts
Requires: google-noto-sans-gurmukhi-fonts google-noto-sans-hebrew-fonts google-noto-sans-kannada-fonts
Requires: google-noto-sans-khmer-fonts google-noto-sans-lao-fonts google-noto-sans-malayalam-fonts
Requires: google-noto-sans-myanmar-fonts google-noto-sans-sinhala-fonts google-noto-sans-tamil-fonts
Requires: google-noto-sans-telugu-fonts google-noto-sans-thai-fonts google-noto-sans-ethiopic-fonts
Requires: google-noto-sans-oriya-fonts
# The desktop draws with Vulkan, and lvp does it without a graphics card.
Requires: Mesa-dri Mesa-libEGL1 google-noto-coloremoji-fonts gdk-pixbuf-loader-rsvg google-noto-sans-fonts libvulkan_lvp
Recommends: libvulkan_intel libvulkan_nouveau libvulkan_radeon
Recommends: MozillaFirefox NetworkManager-connection-editor google-noto-sans-cjk-fonts gvfs-backend-gphoto gvfs-backends
%else
Requires: google-noto-sans-arabic-vf-fonts google-noto-sans-armenian-vf-fonts google-noto-sans-bengali-vf-fonts
Requires: google-noto-sans-devanagari-vf-fonts google-noto-sans-georgian-vf-fonts google-noto-sans-gujarati-vf-fonts
Requires: google-noto-sans-gurmukhi-vf-fonts google-noto-sans-hebrew-vf-fonts google-noto-sans-kannada-vf-fonts
Requires: google-noto-sans-khmer-vf-fonts google-noto-sans-lao-vf-fonts google-noto-sans-malayalam-vf-fonts
Requires: google-noto-sans-myanmar-vf-fonts google-noto-sans-sinhala-vf-fonts google-noto-sans-tamil-vf-fonts
Requires: google-noto-sans-telugu-vf-fonts google-noto-sans-thai-vf-fonts google-noto-sans-ethiopic-vf-fonts
Requires: google-noto-sans-oriya-vf-fonts
Requires: google-noto-color-emoji-fonts google-noto-sans-vf-fonts mesa-dri-drivers mesa-libEGL mesa-vulkan-drivers
Recommends: firefox galculator google-noto-sans-cjk-vf-fonts gvfs-gphoto2 gvfs-mtp nm-connection-editor
%endif
Recommends: 7zip atril bolt brightnessctl bubblewrap bzip2 celluloid curl dnsmasq file-roller gammastep gvfs iio-sensor-proxy mousepad orca
Recommends: pavucontrol power-profiles-daemon qrencode ristretto swappy switcheroo-control tumbler udisks2 upower wf-recorder wl-mirror xfce4-taskmanager xz zstd /usr/bin/tesseract

# A calendar server needs a keyring, and the use from afar wayvnc.
Suggests: gnome-keyring wayvnc /usr/bin/openssl

%description
A floating bar, a start menu that also finds files and does sums, windows that arrange themselves, and settings
in one place. The login screen offers it as "Plumora", beside the desktops that are there already. These stay as
they are.

%install
mkdir -p %{buildroot}
cp -r --no-dereference --preserve=mode,links %{root}/. %{buildroot}/

%post
/usr/libexec/plumora-fit || :

%triggerin -- zenity
/usr/libexec/plumora-fit || :

%preun
[ "$1" != 0 ] || /usr/libexec/plumora-fit undo || :

%files -f %{list}
