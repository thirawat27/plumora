# The files are ready: package/make.sh says where they lie.
%global debug_package %{nil}
%global __provides_exclude ^(%{private})\\.so
%global __requires_exclude ^(%{private})\\.so
%global __brp_check_rpaths %{nil}
%global _build_id_links none

Name: plumora
Version: %{number}
Release: 1.%{place}
Summary: The Plumora desktop
License: GPL-3.0-only AND Apache-2.0
URL: https://github.com/thirawat27/plumora
Requires: google-noto-sans-fonts
# Without it nobody but root may go to another console.
Requires: polkit
Requires: xkeyboard-config
# The programs look for the library of Wayland and the loader of Vulkan only when they run.
%if 0%{?suse_version}
Requires: Mesa-dri
Requires: dbus-1-tools
Requires: libvulkan1
# This one draws with the processor. Those for the graphics cards come by themselves.
Requires: libvulkan_lvp
Requires: libwayland-client0
Requires: systemd
Requires: xwayland
Recommends: google-noto-coloremoji-fonts
Recommends: gstreamer-plugins-bad
Recommends: gstreamer-plugins-base
Recommends: gstreamer-plugins-good
Recommends: gstreamer-utils
# To unlock with a security key.
Suggests: pam_u2f
%else
Requires: dbus-tools
Requires: libwayland-client
Requires: mesa-vulkan-drivers
Requires: systemd-pam
Requires: vulkan-loader
Requires: xorg-x11-server-Xwayland
Recommends: google-noto-color-emoji-fonts
Recommends: gstreamer1
Recommends: gstreamer1-plugins-bad-free
Recommends: gstreamer1-plugins-base
Recommends: gstreamer1-plugins-good
# To unlock with a security key.
Suggests: pam-u2f
Suggests: pamu2fcfg
%endif
# To show the screen to others, to make videos of it, and to join a Wi-Fi with a code.
Recommends: pipewire
Recommends: wireplumber
Recommends: zbar

%description
A desktop for Wayland with its own window manager.

%install
cp -a %{ready}/. %{buildroot}/

%files -f %{list}
