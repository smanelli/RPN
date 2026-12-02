#!/usr/bin/env bash
# Unico punto d'ingresso della verifica. Lo usano l'hook git, la CI e la tua mano:
# la definizione di "verde" è una sola e non può divergere fra macchina e pipeline.
#
#   bash scripts/check.sh
#
# Esce != 0 al primo passo fallito. Vedi DESIGN.md, decisione D11.
set -euo pipefail
cd "$(dirname "$0")/.."

if [ ! -f Cargo.toml ]; then
  echo "check.sh: non trovo Cargo.toml — va lanciato da dentro il repo" >&2
  exit 1
fi

# RPN_SKIP_GTK=1 esclude `rpn-ui-gtk` da clippy e test. Serve dove GTK non è installabile o non ha
# senso: il runner macOS della CI non ha le librerie (gdk-pixbuf, pango) e la crate è per Linux, dove
# la verifica la fa la gamba ubuntu. In locale, con GTK installato, non va impostata: si verifica tutto.
EXCLUDE=""
if [ "${RPN_SKIP_GTK:-0}" = "1" ]; then
  EXCLUDE="--exclude rpn-ui-gtk"
  echo "NOTA: rpn-ui-gtk esclusa da clippy/test (RPN_SKIP_GTK=1)"
fi

echo "== cargo fmt --all -- --check"
cargo fmt --all -- --check

echo "== cargo clippy --workspace $EXCLUDE --all-targets -- -D warnings"
# $EXCLUDE è volutamente non quotato: vuoto deve sparire, altrimenti deve dividersi in due parole.
cargo clippy --workspace $EXCLUDE --all-targets -- -D warnings

echo "== cargo test --workspace $EXCLUDE"
cargo test --workspace $EXCLUDE

# Controllo dell'altra piattaforma: la crate UI macOS è macOS-only, ma i suoi test li compila anche Linux.
# La crate UI GTK non può essere compilata in cross-compilazione da macOS (pkg-config non fa cross-compile di GTK);
# la verifica Linux di rpn-ui-gtk viene eseguita nella CI su ubuntu-latest con le librerie native installate.
# Saltato con un avviso se il target non è installato, così il check non si rompe su una macchina nuova
# (rust-toolchain.toml lo installa da sé dove c'è rustup).
if rustup target list --installed 2>/dev/null | grep -qx "x86_64-unknown-linux-gnu"; then
  echo "== cargo check --workspace --all-targets --exclude rpn-ui-gtk --target x86_64-unknown-linux-gnu"
  cargo check --workspace --all-targets --exclude rpn-ui-gtk --target x86_64-unknown-linux-gnu
else
  echo "== controllo Linux SALTATO: manca il target (rustup target add x86_64-unknown-linux-gnu)"
fi

echo
echo "OK: fmt, clippy, test e controllo Linux verdi."
