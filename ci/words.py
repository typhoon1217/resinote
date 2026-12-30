#!/usr/bin/env python3
"""Every text in the code must be in crates/core/src/words.json, for Japanese and Chinese."""
import json, pathlib, re, sys

root = pathlib.Path(__file__).parent.parent
words = json.loads((root / "crates/core/src/words.json").read_text())
text = r'"((?:[^"\\]|\\.)*)"'
found, missing = set(), []
for folder, kind in ("crates", "rs"), ("ios", "swift"), ("android/app/src/main", "kt"):
    for file in sorted((root / folder).rglob(f"*.{kind}")):
        if file.name == "lang.rs":
            continue
        for en, ko in re.findall(rf"\btr\(\s*{text}\s*,\s*{text}\s*,?\s*\)", file.read_text()):
            found |= {en, f"{en}#{ko}"}
            if en not in words:
                missing.append(f"{file.relative_to(root)}: {en}")
for line in missing:
    print(line)
if len(found) < 100:
    sys.exit("the texts were not found")
for en, all in words.items():
    if any(w.count("{}") != en.count("{}") or not w.strip() for w in all):
        missing.append(en)
        print("words.json:", en)
if "-v" in sys.argv:
    print("not in the code:", sorted(set(words) - found))
sys.exit(bool(missing))
