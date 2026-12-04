#!/usr/bin/env bash
# Verifica che il bundle macOS sia stato ricostruito DOPO l'ultima modifica ai sorgenti.
#
# Perché esiste: dopo un revert ho verificato il codice, spinto, e detto «riapri l'app»
# senza ricostruire target/RPN.app — Stefano ha continuato a vedere il layout vecchio
# e a riferire difetti già corretti. Un artefatto stantio fa sembrare rotto ciò che è
# sistemato, e fa perdere un giro intero.
#
# Uso:  bash scripts/verify-bundle.sh
# Esce 0 se il bundle è aggiornato, 1 se è stantio o manca.

set -euo pipefail
cd "$(dirname "$0")/.."

BUNDLE="target/RPN.app"
BIN="$BUNDLE/Contents/MacOS/rpn-app"

if [ ! -x "$BIN" ]; then
    echo "MANCA: $BIN non esiste. Esegui: bash scripts/make-app-bundle.sh"
    exit 1
fi

# Il sorgente più recente della UI macOS e del motore.
NEWEST_SRC=$(find crates/rpn-core/src crates/rpn-ui-macos/src -name '*.rs' -newer "$BIN" -print -quit || true)

if [ -n "$NEWEST_SRC" ]; then
    echo "STANTIO: $NEWEST_SRC è più recente del binario del bundle."
    echo "         Il bundle contiene codice vecchio: esegui: bash scripts/make-app-bundle.sh"
    exit 1
fi

BIN_DATE=$(stat -f '%Sm' "$BIN")
echo "OK: bundle aggiornato (binario del $BIN_DATE, nessun sorgente più recente)."
