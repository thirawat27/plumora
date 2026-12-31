# The files are ready: package/greeter/make.sh says where they lie.
%global debug_package %{nil}
%global _build_id_links none
%global __brp_check_rpaths %{nil}

Name: plumora-greeter
Version: %{number}
Release: 1.%{place}
Summary: The login screen of the Plumora desktop, for greetd
License: GPL-3.0-only
URL: https://github.com/thirawat27/plumora
Requires: greetd
Requires: plumora = %{version}-%{release}

%description
It does not switch itself on: /usr/share/doc/plumora-greeter/greeter.md says how to do that.

%install
cp -a %{ready}/. %{buildroot}/

%files
/usr/bin/plumora-greeter
/usr/share/doc/plumora-greeter
