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
Requires: dbus-tools
Requires: google-noto-sans-fonts
# The programs look for these two only when they run.
Requires: libwayland-client
Requires: mesa-vulkan-drivers
Requires: vulkan-loader
Recommends: google-noto-color-emoji-fonts
# Without it nobody but root may go to another console.
Requires: polkit
Requires: systemd-pam
Requires: xkeyboard-config
Requires: xorg-x11-server-Xwayland
Conflicts: undora

%description
A desktop for Wayland with its own window manager.

%install
cp -a %{ready}/. %{buildroot}/

%files -f %{list}
