#!/usr/bin/env python3
"""Trasforma la proposta del banco di prova in un piano di modifica del codice Rust.

    python3 tools/layout/export.py proposta-layout.json [--dump tools/layout/dump.json]

Il file di proposta esce dal banco (`Copia JSON` / `Scarica proposta .json`) e contiene solo
le differenze rispetto al dump: qui vengono validate contro il dump attuale e tradotte in
"cosa toccare e dove", distinguendo quattro casi:

  1. tutta una fascia si e' mossa insieme      -> si cambia **una costante** di geometry.rs;
  2. si e' mosso un tasto solo, in un gruppo   -> valore esplicito nel blocco del tasto, o
     a formula                                   formula, dentro spec.rs (riga indicata);
  3. si e' mossa una larghezza/altezza uniforme -> costante di misura di geometry.rs;
  4. il tasto non esiste piu' nel dump          -> proposta rifiutata (il codice e' cambiato).

Non tocca nulla: stampa il piano e lo scrive in tools/layout/piano.md. L'applicazione delle
modifiche resta un atto esplicito (e verificabile: vedi check_dump.sh).
"""

from __future__ import annotations

import argparse
import json
import pathlib
import re
import sys
from collections import defaultdict

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parent.parent
SPEC = ROOT / "crates" / "rpn-layout" / "src" / "spec.rs"
GEOM = ROOT / "crates" / "rpn-layout" / "src" / "geometry.rs"

# Cosa legge ciascun gruppo: serve a dire dove si va a mettere le mani.
GROUP_TARGETS = {
    "keypad": ["KEYPAD_COLS_*", "KEYPAD_ROWS_Y", "KEYPAD_ROW_STEP", "KEYPAD_BUTTON_WIDTH", "KEYPAD_BUTTON_HEIGHT"],
    "capsule": ["CAPSULE_START_X_*", "CAPSULE_Y_*", "CAPSULE_WIDTH", "CAPSULE_SPACING", "CAPSULE_HEIGHT"],
    "memory": ["MEMORY_BUTTON_COLS(_PROGRAMMER)", "MEMORY_BUTTON_Y_*", "MEMORY_BUTTON_WIDTH", "MEMORY_BUTTON_HEIGHT"],
    "scientific": ["SCI_COLS", "SCI_ROW_1_Y", "SCI_ROW_2_Y", "SCI_BUTTON_WIDTH", "SCI_BUTTON_HEIGHT"],
    "hex": ["HEX_BUTTON_X", "HEX_ROWS_Y", "HEX_BUTTON_WIDTH", "HEX_BUTTON_HEIGHT"],
    "bit_op": ["BIT_OP_BUTTON_X", "BIT_OP_ROWS_Y", "BIT_OP_BUTTON_WIDTH", "BIT_OP_BUTTON_HEIGHT"],
    "base": ["BASE_BUTTON_Y", "BASE_BUTTON_STEP", "BASE_BUTTON_WIDTH", "BASE_BUTTON_HEIGHT"],
    "bit_row": ["BIT_ROW_Y", "BIT_BUTTON_WIDTH", "BIT_BUTTON_HEIGHT", "(formula in spec.rs: 16 + byte*63 + bit*7)"],
    "second": ["SECOND_BUTTON_X/Y/WIDTH/HEIGHT", "BASE_SECOND_BUTTON_*"],
    "toggle": ["TOGGLE_BUTTON_X", "TOGGLE_BUTTON_Y", "TOGGLE_WIDTH", "TOGGLE_HEIGHT"],
    "angle": ["ANGLE_BUTTON_X/Y/WIDTH/HEIGHT", "ANGLE_BUTTON_FONT_SIZE"],
}

FIELD_NAME = {"x": "x", "y": "y", "w": "larghezza", "h": "altezza"}

# Per come sono nominati in geometry.rs: dove cercare la costante di un campo.
FIELD_PATTERN = {
    "x": ("COL", "_X"),
    "y": ("ROW", "_Y"),
    "w": ("WIDTH",),
    "h": ("HEIGHT",),
}

# Prefissi attesi nei nomi delle costanti di ciascun gruppo: le candidate che li portano
# vengono mostrate per prime, le altre restano come "da verificare".
GROUP_PREFIX = {
    "keypad": ("KEYPAD",), "capsule": ("CAPSULE",), "memory": ("MEMORY",),
    "scientific": ("SCI",), "hex": ("HEX",), "bit_op": ("BIT_OP", "BIT_"),
    "base": ("BASE",), "bit_row": ("BIT_",), "second": ("SECOND",),
    "toggle": ("TOGGLE",), "angle": ("ANGLE",),
}

# I gruppi il cui corpo vero (le coordinate) sta in una funzione specifica della vista.
GROUP_BODY = {
    ("keypad", "standard"): "keypad_button_specs_scientific",
    ("keypad", "scientific"): "keypad_button_specs_scientific",
    ("keypad", "programmer"): "keypad_button_specs_programmer",
}


def parse_consts(path: pathlib.Path):
    """Legge da geometry.rs le costanti: scalari f64 e array [f64; N].

    Serve a indicare *quale* costante cambiare invece di lasciarlo cercare a mano.
    Le voci non numeriche (riferimenti ad altre costanti, tuple) vengono saltate.
    """
    text = path.read_text(encoding="utf-8")
    scalars: dict[str, float] = {}
    arrays: dict[str, list[float | None]] = {}
    for name, val in re.findall(r"pub const (\w+): f64 = (-?[0-9.]+);", text):
        scalars[name] = float(val)
    for name, body in re.findall(r"pub const (\w+): \[f64; \d+\] = \[([^\]]*)\];", text):
        items: list[float | None] = []
        for piece in body.split(","):
            piece = piece.strip()
            items.append(float(piece) if re.fullmatch(r"-?[0-9.]+", piece) else None)
        arrays[name] = items
    return scalars, arrays


def candidates(field: str, old: float, new: float, scalars, arrays, group: str = ""):
    """Costanti che oggi valgono `old` e potrebbero diventare `new` per quel campo."""
    pats = FIELD_PATTERN[field]
    hits = []
    for name, val in sorted(scalars.items()):
        if any(p in name for p in pats) and abs(val - old) < 1e-9:
            hits.append(f"`{name}`: {fmt(val)} → {fmt(new)}")
    for name, items in sorted(arrays.items()):
        if not any(p in name for p in pats):
            continue
        where = [i for i, v in enumerate(items) if v is not None and abs(v - old) < 1e-9]
        for i in where:
            hits.append(f"`{name}[{i}]`: {fmt(old)} → {fmt(new)}")
    pre = GROUP_PREFIX.get(group, ())
    hits.sort(key=lambda h: 0 if any(p in h.split("`")[1].split("[")[0] and h.split("`")[1].split("[")[0].startswith(p) for p in pre) else 1)
    return hits


def fn_lines(path: pathlib.Path) -> dict[str, tuple[int, int]]:
    """Righe (inizio, fine) di ogni funzione del file, per indicare dove si mette mano."""
    text = path.read_text(encoding="utf-8").splitlines()
    out: dict[str, tuple[int, int]] = {}
    for i, line in enumerate(text):
        m = re.match(r"\s*(?:pub )?fn (\w+)", line)
        if not m:
            continue
        depth = 0
        started = False
        for j in range(i, len(text)):
            depth += text[j].count("{") - text[j].count("}")
            if "{" in text[j]:
                started = True
            if started and depth <= 0:
                out[m.group(1)] = (i + 1, j + 1)
                break
    return out


def fmt(n: float) -> str:
    return str(int(n)) if abs(n - round(n)) < 1e-9 else f"{n:.1f}"


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("proposal")
    ap.add_argument("--dump", default=str(HERE / "dump.json"))
    args = ap.parse_args()

    prop = json.loads(pathlib.Path(args.proposal).read_text(encoding="utf-8"))
    dump = json.loads(pathlib.Path(args.dump).read_text(encoding="utf-8"))

    idx = {(v["mode"], g["name"], b["i"]): (v, g, b) for v in dump["views"] for g in v["groups"] for b in g["buttons"]}
    lines = fn_lines(SPEC)
    scalars, arrays = parse_consts(GEOM)

    changes = prop.get("changes", [])
    if not changes:
        print("nessuna modifica nella proposta")
        return 0

    # validazione: la proposta deve parlare di tasti che esistono ancora, com'erano
    stale = []
    for c in changes:
        key = (c["view"], c["group"], c["index"])
        found = idx.get(key)
        if found is None:
            stale.append(f"{key}: tasto assente dal dump")
            continue
        _, _, b = found
        for f, old in c["from"].items():
            cur = {"x": b["x"], "y": b["y"], "w": b["w"], "h": b["h"]}[f]
            if abs(cur - old) > 1e-9:
                stale.append(f"{key} «{c['title']}»: {f} nel dump e' {fmt(cur)}, la proposta parte da {fmt(old)}")
    if stale:
        print("PROPOSTA NON VALIDA — il codice e' cambiato dopo il disegno:\n", file=sys.stderr)
        for s in stale:
            print(f"  · {s}", file=sys.stderr)
        print("\nrigenera il banco: cargo run -p rpn-layout --example dump_layout -- tools/layout/dump.json && python3 tools/layout/make_studio.py", file=sys.stderr)
        return 2

    # raggruppa: delta uniformi per (vista, gruppo, campo) = una sola costante da cambiare
    by_group: dict[tuple[str, str], list[dict]] = defaultdict(list)
    for c in changes:
        by_group[(c["view"], c["group"])].append(c)

    out = ["# Piano di modifica del layout", ""]

    for (view, group), items in sorted(by_group.items()):
        g0 = idx[(view, group, items[0]["index"])][1]
        fn = GROUP_BODY.get((group, view), g0["source"])
        loc = lines.get(fn)
        where = f"`crates/rpn-layout/src/spec.rs` {loc[0]}-{loc[1]}" if loc else "`crates/rpn-layout/src/spec.rs`"
        out.append(f"## {view} / {group} — {len(items)} tasti (da `{fn}` in {where})")
        out.append("")
        out.append("costanti che questo gruppo legge: " + ", ".join(f"`{x}`" for x in GROUP_TARGETS.get(group, [])))
        out.append("")

        per_field: dict[str, list[dict]] = defaultdict(list)
        for c in items:
            for f in c["fields"]:
                per_field[f].append(c)

        for f, its in sorted(per_field.items()):
            deltas = {round(c["to"][f] - c["from"][f], 3) for c in its}
            olds = {round(c["from"][f], 3) for c in its}
            if len(deltas) == 1 and (len(olds) == 1 or f in ("w", "h")):
                d = deltas.pop()
                base = sorted(olds)
                descr = f"{len(its)} tasti insieme, {fmt(d)} punti"
                mov = " → ".join([", ".join(fmt(o) for o in base), ", ".join(fmt(o + d) for o in base)])
                out.append(f"- **{FIELD_NAME[f]}: {descr}** ({mov})")
                if f in ("w", "h"):
                    out.append(f"  - misura uniforme del gruppo: e' la costante di {'larghezza' if f == 'w' else 'altezza'}")
                else:
                    out.append(f"  - tutti i tasti alla stessa {FIELD_NAME[f]} si sono mossi dello stesso passo: "
                               f"e' la costante di {'fascia' if f == 'y' else 'colonna'} da aggiornare di {fmt(d)}")
                for c in its[:1]:
                    hits = candidates(f, c["from"][f], c["to"][f], scalars, arrays, group)
                    pre = GROUP_PREFIX.get(group, ())
                    for i, h in enumerate(hits[:4]):
                        nome = h.split("`")[1]
                        probabile = any(nome.startswith(pr) for pr in pre)
                        out.append(f"    - {'probabile' if probabile else 'da verificare'} in `geometry.rs`: {h}")
                    if not hits:
                        out.append("    - nessuna costante di `geometry.rs` con questo valore e questo nome: "
                                   "il numero e' scritto nel blocco/formula del tasto in `spec.rs`")
            else:
                out.append(f"- {FIELD_NAME[f]}: {len(its)} tasti con passi diversi (tasto per tasto)")
                for c in sorted(its, key=lambda c: c["index"]):
                    out.append(f"  - «{c['title']}» (indice {c['index']}): {FIELD_NAME[f]} "
                               f"{fmt(c['from'][f])} → {fmt(c['to'][f])}")
        out.append("")
        out.append("Verifica (prova che la modifica fa esattamente la proposta):\n"
                   "```\n"
                   "cargo run -q -p rpn-layout --example dump_layout -- tools/layout/dump.json\n"
                   "python3 tools/layout/verify.py " + str(args.proposal) + "\n"
                   "cargo test -p rpn-layout\n"
                   "```")
        out.append("")

    text = "\n".join(out)
    print(text)
    (HERE / "piano.md").write_text(text + "\n", encoding="utf-8")
    print(f"\n(piano scritto in {HERE / 'piano.md'} — {len(changes)} tasti, {len(by_group)} gruppi)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
