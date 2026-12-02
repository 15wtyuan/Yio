"""Join the two standard-museum replays by specimen ID and compiled museum package."""

import argparse
import csv
import json
from pathlib import Path


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("behavior", type=Path, help="behavior_museum.py report.json")
    parser.add_argument("visual", type=Path, help="directory of visual_museum.py per-ID reports")
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    behavior = json.loads(args.behavior.read_bytes())
    digest = behavior["package_sha256"]
    with Path(__file__).with_name("specimens.tsv").open(encoding="utf-8") as f:
        catalog = list(csv.DictReader(f, delimiter="\t"))
    rows = {}
    for specimen in catalog:
        id_ = specimen["id"]
        source = behavior["catalog"][id_]
        issue = 47 if id_[0] in "LICHE" else 46
        if source["issue"] != issue or source["legacy"] != specimen["legacy"]:
            raise ValueError(f"{id_}: catalog ownership or M2 association changed")
        row = {"issue": issue, "legacy": specimen["legacy"], "m2_steps": source["m2_steps"]}
        if issue == 46:
            data = json.loads((args.visual / f"{id_}.json").read_bytes())
            if (data["id"], data["package_sha256"]) != (id_, digest):
                raise ValueError(f"{id_}: visual run used a different specimen or package")
            row.update(commit=data["commit"], godot=data["godot"]["status"], chromium=data["chromium"]["status"])
        else:
            data = behavior["specimens"][id_]
            row.update(commit=behavior["commit"], godot=data["godot_status"], chromium=data["chromium_status"])
        rows[id_] = row
    if len(rows) != 70 or sum(r["m2_steps"] > 0 for r in rows.values()) != 60:
        raise ValueError("Expected 70 catalog entries mapped to 60 M2 scenarios")
    args.output.write_text(json.dumps({"package_sha256": digest, "specimens": rows}, ensure_ascii=False, indent=2)
                           + "\n", encoding="utf-8")
    return int(any(r[h] != "pass" for r in rows.values() for h in ("godot", "chromium")))


if __name__ == "__main__":
    raise SystemExit(main())
