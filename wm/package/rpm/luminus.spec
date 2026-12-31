# The files are ready: package/make.sh says where they lie.
%global debug_package %{nil}
%global __provides_exclude ^(%{private})\\.so
%global __requires_exclude ^(%{private})\\.so
%global __brp_check_rpaths %{nil}
%global _build_id_links none

Name: luminus
Version: %{number}
Release: 1.%{place}
Summary: A Wayland window manager that is easy to set up
License: Apache-2.0 AND MIT
URL: https://github.com/thirawat27/luminus
# Without it nobody but root may go to another console.
Requires: polkit
Requires: systemd-pam
Requires: xkeyboard-config
Recommends: foot
Recommends: mesa-dri-drivers
Recommends: xorg-x11-server-Xwayland

%description
One line in a file for each thing, changes that count at once, tabs, windows
that arrange themselves, blur and round corners.

%install
cp -a %{ready}/. %{buildroot}/

%files -f %{list}
