#!/usr/bin/env python3
"""Erzeugt die App-Icons aus Lucide (ISC) und die Liste für Rust.

    python3 erzeugen.py <pfad zu lucide-vue-next/dist/esm/icons>

Strichfarbe ist der Platzhalter #ffffff; der Renderer färbt mit den Tokens.
"""
import json, pathlib, re, sys

NAMEN = """mail mail-open inbox send archive star trash-2 reply forward paperclip search plus x check
chevron-right chevron-down chevron-left chevron-up refresh-cw settings user users calendar clock
file file-text folder folder-open chart-column chart-line chart-pie trending-up trending-down
package shopping-cart euro building-2 briefcase phone map-pin globe link external-link download
upload funnel arrow-up-down arrow-up arrow-down eye pencil copy bell info circle-alert circle-check
triangle-alert lock key-round tag bookmark heart house list layout-grid table database server cloud
image video music play pause mic message-square sparkles bot zap flag sun moon log-out menu
ellipsis circle dot""".split()

quelle = pathlib.Path(sys.argv[1])
ziel = pathlib.Path(__file__).parent / "lucide"
ziel.mkdir(exist_ok=True)
zeilen = []
for name in NAMEN:
    js = (quelle / f"{name}.js").read_text()
    teile = re.findall(r'\[\s*"(\w+)",\s*(\{[^}]*\})\s*\]', js)
    innen = ""
    for tag, attr in teile:
        attr = re.sub(r'([\w-]+):\s', r'"\1": ', attr)
        werte = json.loads(attr)
        werte.pop("key", None)
        innen += "<" + tag + "".join(f' {k}="{v}"' for k, v in werte.items()) + " />"
    svg = ('<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" '
           'fill="none" stroke="#ffffff" stroke-width="2" stroke-linecap="round" '
           f'stroke-linejoin="round">{innen}</svg>\n')
    (ziel / f"{name}.svg").write_text(svg)
    zeilen.append(f'    ("{name}", include_bytes!("../icons/lucide/{name}.svg")),')
rust = ("// Erzeugt von crates/app/icons/erzeugen.py – nicht von Hand ändern.\n"
        "pub const ICONS: &[(&str, &[u8])] = &[\n" + "\n".join(zeilen) + "\n];\n")
(pathlib.Path(__file__).parent.parent / "src" / "icons_liste.rs").write_text(rust)
print(len(NAMEN), "Icons")
