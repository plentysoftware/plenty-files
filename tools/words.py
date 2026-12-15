#!/usr/bin/env python3
"""Writes crates/files/words/en.json from 0.20.4's app/src/main/res/values/*strings.xml: every string by its name,
as Android shows it (escapes undone, quotes and runs of spaces as Android reads them), plurals as name#one and
name#other. Run from the repo root:

    python3 tools/words.py
"""
import json
import re
import xml.etree.ElementTree as ET

SRCS = ["app/src/main/res/values/strings.xml", "app/src/main/res/values/plenty_files_strings.xml",
        "app/src/main/res/values/plenty_files_040_strings.xml", "app/src/main/res/values/plenty_files_more_strings.xml"]
OUT = "crates/files/words/en.json"
ESCAPES = {"n": "\n", "t": "\t"}


def shown(el):
    raw = "".join(el.itertext()).strip()
    quoted = len(raw) >= 2 and raw.startswith('"') and raw.endswith('"')
    if quoted:
        raw = raw[1:-1]
    else:
        raw = re.sub(r"\s+", " ", raw)
    out, i = [], 0
    while i < len(raw):
        if raw[i] == "\\" and i + 1 < len(raw):
            out.append(ESCAPES.get(raw[i + 1], raw[i + 1]))
            i += 2
        else:
            out.append(raw[i])
            i += 1
    return "".join(out)


def main():
    words = {}
    for src in SRCS:
        for el in ET.parse(src).getroot():
            name = el.get("name")
            if el.tag == "string":
                words[name] = shown(el)
            elif el.tag == "plurals":
                for item in el.findall("item"):
                    words[name + "#" + item.get("quantity")] = shown(item)
    doc = {
        "about": "Plenty Files' own words, exactly as 0.20.4's res/values/*strings.xml (made by tools/words.py). "
        "Plurals as name#one / name#other.",
        "words": dict(sorted(words.items())),
    }
    with open(OUT, "w", encoding="utf-8") as f:
        json.dump(doc, f, ensure_ascii=False, indent=2)
        f.write("\n")
    print(len(words), "words")


if __name__ == "__main__":
    main()
