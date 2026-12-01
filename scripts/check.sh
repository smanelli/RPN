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

echo
echo "OK: fmt, clippy e test verdi."
