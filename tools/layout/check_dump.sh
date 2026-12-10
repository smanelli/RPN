#!/usr/bin/env bash
# Rigenera il dump dal codice e lo confronta con quello committato.
# Se differiscono, il banco di prova (studio.html) sta mostrando numeri vecchi:
# rigenerare con `python3 tools/layout/make_studio.py` e riproporre il layout.
set -euo pipefail
cd "$(dirname "$0")/../.."

mkdir -p target/dumps
tmp="target/dumps/dump_check.json"
trap 'rm -f "$tmp"' EXIT

cargo run -q -p rpn-layout --example dump_layout -- "$tmp" >/dev/null

if diff -q "$tmp" tools/layout/dump.json >/dev/null; then
  echo "ok: il dump committato corrisponde al codice"
  python3 tools/layout/make_studio.py --check
else
  echo "DIVERGE: il dump committato non corrisponde piu' al codice" >&2
  diff "$tmp" tools/layout/dump.json | head -20 >&2
  echo >&2
  echo "rigenera: cargo run -p rpn-layout --example dump_layout -- tools/layout/dump.json && python3 tools/layout/make_studio.py" >&2
  exit 1
fi
