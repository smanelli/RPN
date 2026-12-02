#!/usr/bin/env bash
# Costruisce il bundle .app vero per macOS (RPN.app).
#
#   bash scripts/make-app-bundle.sh
#
# È idempotente e stampa il percorso del bundle generato.
set -euo pipefail
cd "$(dirname "$0")/.."

if [ ! -f Cargo.toml ]; then
  echo "make-app-bundle.sh: non trovo Cargo.toml — va lanciato dal workspace" >&2
  exit 1
fi

# 1. Compilazione in modalità release
cargo build --release -p rpn-ui-macos

# 2. Creazione della struttura del bundle macOS
APP_DIR="target/RPN.app"
MACOS_DIR="$APP_DIR/Contents/MacOS"
RESOURCES_DIR="$APP_DIR/Contents/Resources"

mkdir -p "$MACOS_DIR"
mkdir -p "$RESOURCES_DIR"

# 3. Copia del binario compilato
cp "target/release/rpn-app" "$MACOS_DIR/rpn-app"
chmod +x "$MACOS_DIR/rpn-app"

# 4. Estrazione della versione da Cargo
CARGO_PKG_VERSION=$(cargo metadata --no-deps --format-version 1 | sed -n 's/.*"name":"rpn-ui-macos","version":"\([^"]*\)".*/\1/p')
if [ -z "$CARGO_PKG_VERSION" ]; then
  CARGO_PKG_VERSION="0.1.0"
fi

# 5. Gestione opzionale dell'icona
ICON_ENTRY=""
if [ -f "assets/AppIcon.icns" ]; then
  cp "assets/AppIcon.icns" "$RESOURCES_DIR/AppIcon.icns"
  ICON_ENTRY="    <key>CFBundleIconFile</key>
    <string>AppIcon</string>"
fi

# Scrittura di Info.plist
cat <<EOF > "$APP_DIR/Contents/Info.plist"
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundlePackageType</key>
    <string>APPL</string>
    <key>CFBundleName</key>
    <string>RPN</string>
    <key>CFBundleDisplayName</key>
    <string>RPN</string>
    <key>CFBundleIdentifier</key>
    <string>it.smanelli.rpn</string>
    <key>CFBundleExecutable</key>
    <string>rpn-app</string>
    <key>CFBundleShortVersionString</key>
    <string>${CARGO_PKG_VERSION}</string>
    <key>CFBundleVersion</key>
    <string>${CARGO_PKG_VERSION}</string>
    <key>LSMinimumSystemVersion</key>
    <string>11.0</string>
    <key>NSHighResolutionCapable</key>
    <true/>
    <key>LSApplicationCategoryType</key>
    <string>public.app-category.utilities</string>
${ICON_ENTRY}
</dict>
</plist>
EOF

# 6. Stampa del percorso del bundle
echo "$APP_DIR"
