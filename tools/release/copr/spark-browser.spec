# Spark for Fedora, built in Copr (tonho/SparkBrowser) by .github/workflows/copr.yml.
#
# This does not compile Spark: it repackages the .rpm that the release workflow built, signed and
# published on GitHub, so the Copr package holds exactly the published files. The workflow replaces
# @VERSION@, @RPM_FILE@ and @DATE@ before building the source package.
#
# The GitHub .rpm is named "spark" inside; this package replaces it, so someone who installed it by
# hand moves to the Copr repository at the next "dnf upgrade".

# A prebuilt, already stripped binary: nothing to split into debug packages or strip again.
%global debug_package %{nil}
%global _build_id_links none
%global __strip /bin/true

Name:           spark-browser
Version:        @VERSION@
Release:        1%{?dist}
Summary:        Fast, private web browser built with Rust and Tauri
License:        Apache-2.0
URL:            https://github.com/BadTonho/SparkBrowser
Source0:        @RPM_FILE@

ExclusiveArch:  x86_64
BuildRequires:  cpio
BuildRequires:  rpm
Requires:       hicolor-icon-theme
Recommends:     pulseaudio-libs

Provides:       spark = %{version}-%{release}
Obsoletes:      spark < %{version}-%{release}

%description
Spark is an open-source desktop web browser that keeps your data on your
computer, with built-in blocking of ads and trackers, workspaces, split view,
an encrypted password vault and extensions from the Chrome Web Store.

%prep
%setup -q -c -T
rpm2cpio %{SOURCE0} | cpio -idm --quiet
test -x usr/bin/spark-browser

%build
# Nothing to build: the files come from the published release.

%install
mkdir -p %{buildroot}
cp -a usr %{buildroot}/
find %{buildroot} \( -type f -o -type l \) | sed "s|^%{buildroot}||" | sort > files.list
test -s files.list

%files -f files.list

%changelog
* @DATE@ Spark release workflow - @VERSION@-1
- Repackaged from the Spark @VERSION@ release on GitHub.
