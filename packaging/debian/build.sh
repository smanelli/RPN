#!/bin/bash
# Costruisce il pacchetto Debian/Ubuntu di RPN: dist/rpn_<ver>-1_<arch>.deb
#
#   bash packaging/debian/build.sh
#
# Va lanciato da un sistema con dpkg-deb (Debian/Ubuntu). I binari release si compilano qui
# se mancano (`cargo build --release --locked -p rpn-cli -p rpn-ui-gtk`): è lo stesso
# compilato che finisce nel tarball, quindi vale la verifica già fatta su Debian 12 (glibc
# 2.34, GTK 4.8, libadwaita 1.2) e Fedora 45.
set -euo pipefail
cd "$(dirname "$0")/../.."

ver=$(grep -m1 '^version = ' Cargo.toml | cut -d'"' -f2)
arch=$(dpkg --print-architecture)

if [ ! -x target/release/rpn ] || [ ! -x target/release/rpn-app-gtk ]; then
  cargo build --release --locked -p rpn-cli -p rpn-ui-gtk
fi

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
root="$work/pkg"

install -Dm755 target/release/rpn         "$root/usr/bin/rpn"
install -Dm755 target/release/rpn-app-gtk "$root/usr/bin/rpn-app-gtk"
install -Dm644 packaging/common/rpn.desktop "$root/usr/share/applications/rpn.desktop"
install -Dm644 packaging/common/rpn.svg     "$root/usr/share/icons/hicolor/scalable/apps/rpn.svg"
install -Dm644 LICENSE                      "$root/usr/share/doc/rpn/copyright"

installed=$(du -sk "$root/usr" | cut -f1)

# Le dipendenze sono quelle usate davvero dal binario (verificate con ldd): GTK 4 e
# libadwaita (libgtk-4-1 e libadwaita-1-0 su Debian/Ubuntu), glibc >= 2.34 come massima
# versione di simbolo richiesta. Versioni minime: Debian 12 (4.8.3 / 1.2.0) e' il sistema
# piu' vecchio su cui l'app e' stata provata.
mkdir -p "$root/DEBIAN"
cat > "$root/DEBIAN/control" <<EOF
Package: rpn
Version: ${ver}-1
Architecture: ${arch}
Maintainer: Stefano Manelli <smanelli@gmail.com>
Installed-Size: ${installed}
Depends: libgtk-4-1 (>= 4.8), libadwaita-1-0 (>= 1.2), libc6 (>= 2.34)
Section: utils
Priority: optional
Homepage: https://github.com/smanelli/RPN
Description: Calcolatrice RPN con interfaccia grafica GTK4 e riga di comando
 Calcolatrice a notazione polacca inversa (RPN) con interfaccia GTK4 +
 libadwaita e interfaccia a riga di comando. Tre viste (standard,
 scientifica, programmatore), tema chiaro/scuro, preferenze persistite.
EOF

mkdir -p dist
deb="dist/rpn_${ver}-1_${arch}.deb"
dpkg-deb --root-owner-group --build "$root" "$deb" >/dev/null
echo "$deb"
dpkg-deb -c "$deb" | awk '{print $6}' | grep -v '/$' | sort
