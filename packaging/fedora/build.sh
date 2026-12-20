#!/bin/bash
# Costruisce il pacchetto RPM di RPN: dist/rpn-<ver>-1[.fcNN].<arch>.rpm
#
#   bash packaging/fedora/build.sh
#
# Va lanciato dentro un sistema Fedora con rpm-build, cargo, rust, gtk4-devel,
# libadwaita-devel (la CI lo fa in un container fedora:latest). Il sorgente e' l'albero
# di lavoro corrente, esclusi target/, dist/ e .git, dentro un tar con prefisso
# RPN-<ver>/ (lo stesso formato del tarball del tag su GitHub).
set -euo pipefail
cd "$(dirname "$0")/../.."

ver=$(grep -m1 '^version = ' Cargo.toml | cut -d'"' -f2)
specver=$(awk '/^Version:/ {print $2}' packaging/fedora/rpn.spec)
if [ "$specver" != "$ver" ]; then
  echo "packaging/fedora/rpn.spec ha Version $specver ma il workspace e' $ver: aggiornala" >&2
  exit 1
fi

top=$(mktemp -d)
trap 'rm -rf "$top"' EXIT
mkdir -p "$top/BUILD" "$top/BUILDROOT" "$top/RPMS" "$top/SOURCES" "$top/SPECS" "$top/SRPMS"

tar -czf "$top/SOURCES/rpn-$ver.tar.gz" \
  --exclude=./target --exclude=./dist --exclude=./.git --exclude=./.refs \
  --transform "s,^\./,RPN-$ver/," .

rpmbuild -bb --define "_topdir $top" packaging/fedora/rpn.spec

mkdir -p dist
rpmfile=$(find "$top/RPMS" -name '*.rpm' | head -1)
cp "$rpmfile" dist/
echo "dist/$(basename "$rpmfile")"
rpm -qlp "dist/$(basename "$rpmfile")"
