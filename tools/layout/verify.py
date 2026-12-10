#!/usr/bin/env python3
"""Verifica che il codice faccia davvero quello che chiedeva la proposta del banco.

    cargo run -q -p rpn-layout --example dump_layout -- tools/layout/dump.json
    python3 tools/layout/verify.py proposta-layout.json

Confronta il dump **rigenerato** (quindi il codice vero, dopo le modifiche) con i valori
`to` della proposta. Non sa nulla di costanti e blocchi: e' il controllo che chiude il giro,
qualunque cosa si sia toccata — costante di `geometry.rs`, formula o numero nel blocco.

Esce 0 solo se ogni tasto modificato e' esattamente dove lo si voleva.
"""

from __future__ import annotations

import json
import pathlib
import sys

HERE = pathlib.Path(__file__).resolve().parent


def fmt(n: float) -> str:
    return str(int(n)) if abs(n - round(n)) < 1e-9 else f"{n:.1f}"


def main() -> int:
    if len(sys.argv) < 2:
        print(__doc__)
        return 1
    prop = json.loads(pathlib.Path(sys.argv[1]).read_text(encoding="utf-8"))
    dump_path = pathlib.Path(sys.argv[2]) if len(sys.argv) > 2 else HERE / "dump.json"
    dump = json.loads(dump_path.read_text(encoding="utf-8"))

    now = {(v["mode"], g["name"], b["i"]): b
           for v in dump["views"] for g in v["groups"] for b in g["buttons"]}

    ok = 0
    bad = []
    for c in prop.get("changes", []):
        b = now.get((c["view"], c["group"], c["index"]))
        if b is None:
            bad.append(f"{c['view']}/{c['group']}/{c['index']} «{c['title']}»: tasto assente dal dump")
            continue
        diffs = []
        for f in c["fields"]:
            got = {"x": b["x"], "y": b["y"], "w": b["w"], "h": b["h"]}[f]
            want = c["to"][f]
            if abs(got - want) > 1e-9:
                diffs.append(f"{f}: atteso {fmt(want)}, ottenuto {fmt(got)}")
        if diffs:
            bad.append(f"{c['view']}/{c['group']}/{c['index']} «{c['title']}»: " + "; ".join(diffs))
        else:
            ok += 1

    print(f"tasti della proposta: {len(prop.get('changes', []))} — corretti: {ok}, sbagliati: {len(bad)}")
    for b in bad:
        print(f"  · {b}")
    if bad:
        print("\nla modifica al codice non riproduce la proposta: cerca la costante/formula giusta "
              "(il piano in tools/layout/piano.md elenca le candidate)")
        return 1
    print("ok: il codice riproduce esattamente la proposta")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
