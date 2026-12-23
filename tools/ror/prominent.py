#!/usr/bin/env python3
"""Writes the list of organisations that most people mean by an abbreviation.

ROR does not say how well known an organisation is, but it knows its institutes,
subsidiaries and partners. Many of them are a good sign. ERNIE's copy of ROR leaves them out.

    python3 tools/ror/prominent.py v2.17-2026-12-14-ror-data.zip \
        > crates/relmo-server/src/prominent.txt

The dump comes from https://doi.org/10.5281/zenodo.6347574 and is in the public domain (CC0).
"""

import json
import sys
import zipfile

FEWEST_RELATIONS = 10

with zipfile.ZipFile(sys.argv[1]) as archive:
    name = next(name for name in archive.namelist() if name.endswith("ror-data.json"))
    with archive.open(name) as file:
        organisations = json.load(file)

counts = {
    organisation["id"].rsplit("/", 1)[1]: len(organisation.get("relationships", []))
    for organisation in organisations
    if organisation["status"] == "active"
}
print(f"# ROR IDs from {name}, written by tools/ror/prominent.py. Most relations first.")
for identifier, count in sorted(counts.items(), key=lambda entry: (-entry[1], entry[0])):
    if count >= FEWEST_RELATIONS:
        print(identifier)
