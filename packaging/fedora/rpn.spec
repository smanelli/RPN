# Ricetta Fedora/RHEL per RPN (pacchetto `rpn`).
# La costruisce packaging/fedora/build.sh dentro un sistema Fedora: il sorgente e' un
# tarball dell'albero locale (o del tag della release) con prefisso RPN-<versione>/.
# La versione qui sotto deve restare uguale a [workspace.package] version di Cargo.toml:
# build.sh si ferma se divergono.
%global debug_package %{nil}

Name:           rpn
Version:        0.10.0
Release:        1%{?dist}
Summary:        Calcolatrice RPN con interfaccia grafica GTK4 e riga di comando
License:        MIT
URL:            https://github.com/smanelli/RPN
Source0:        rpn-%{version}.tar.gz

BuildRequires:  cargo
BuildRequires:  rust
BuildRequires:  gtk4-devel
BuildRequires:  libadwaita-devel
Requires:       gtk4
Requires:       libadwaita

%description
Calcolatrice a notazione polacca inversa (RPN) con interfaccia grafica GTK4 +
libadwaita e interfaccia a riga di comando. Tre viste (standard, scientifica,
programmatore), tema chiaro/scuro, preferenze persistite.

%prep
%autosetup -n RPN-%{version}

%build
cargo build --release --locked -p rpn-cli -p rpn-ui-gtk

%install
install -Dm755 target/release/rpn         %{buildroot}%{_bindir}/rpn
install -Dm755 target/release/rpn-app-gtk %{buildroot}%{_bindir}/rpn-app-gtk
install -Dm644 packaging/common/rpn.desktop %{buildroot}%{_datadir}/applications/rpn.desktop
install -Dm644 packaging/common/rpn.svg     %{buildroot}%{_datadir}/icons/hicolor/scalable/apps/rpn.svg

%files
%{_bindir}/rpn
%{_bindir}/rpn-app-gtk
%{_datadir}/applications/rpn.desktop
%{_datadir}/icons/hicolor/scalable/apps/rpn.svg
%license LICENSE

%changelog
* Sun Dec 20 2026 Stefano Manelli <smanelli@gmail.com> - 0.10.0-1
- Pacchetti .deb e .rpm nella release
* Sun Dec 20 2026 Stefano Manelli <smanelli@gmail.com> - 0.9.6-1
- Ricetta iniziale
