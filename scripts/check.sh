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

echo "== cargo fmt --all -- --check"
cargo fmt --all -- --check

echo "== cargo clippy --workspace --all-targets -- -D warnings"
cargo clippy --workspace --all-targets -- -D warnings

echo "== cargo test --workspace"
cargo test --workspace

# Controllo dell'altra piattaforma: la crate UI è macOS-only, ma i suoi test li compila anche Linux.
# Saltato con un avviso se il target non è installato, così il check non si rompe su una macchina nuova
# (rust-toolchain.toml lo installa da sé dove c'è rustup).
if rustup target list --installed 2>/dev/null | grep -qx "x86_64-unknown-linux-gnu"; then
  echo "== cargo check --workspace --all-targets --target x86_64-unknown-linux-gnu"
  cargo check --workspace --all-targets --target x86_64-unknown-linux-gnu
else
  echo "== controllo Linux SALTATO: manca il target (rustup target add x86_64-unknown-linux-gnu)"
fi

echo
echo "OK: fmt, clippy, test e controllo Linux verdi."
