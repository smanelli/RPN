#!/usr/bin/env python3
"""Costruisce il banco di prova del layout (studio.html) a partire dal dump di rpn-layout.

Il JSON viene **incorporato** nella pagina invece di essere letto con fetch: cosi' la
pagina funziona anche aperta da file:// (senza server) e nella finestra di anteprima.

    cargo run -p rpn-layout --example dump_layout -- tools/layout/dump.json
    python3 tools/layout/make_studio.py
"""

import json
import pathlib
import sys

HERE = pathlib.Path(__file__).resolve().parent
DUMP = HERE / "dump.json"
TEMPLATE = HERE / "studio_template.html"
OUT = HERE / "studio.html"
MARK = "/*__INJECT__*/ null"


def main() -> int:
    if not DUMP.exists():
        print(f"manca {DUMP}: lancia prima l'esempio dump_layout", file=sys.stderr)
        return 1
    data = json.loads(DUMP.read_text(encoding="utf-8"))
    tpl = TEMPLATE.read_text(encoding="utf-8")
    if MARK not in tpl:
        print(f"segnaposto {MARK!r} assente nel template", file=sys.stderr)
        return 1

    payload = json.dumps(data, ensure_ascii=False, separators=(",", ":"))
    page = tpl.replace(MARK, payload)
    OUT.write_text(page, encoding="utf-8")

    total = sum(len(g["buttons"]) for v in data["views"] for g in v["groups"])
    print(f"scritto {OUT} — {len(data['views'])} viste, {total} tasti, {len(page)//1024} KiB")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
