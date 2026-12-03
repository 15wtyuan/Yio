"""Join the two standard-museum replays by specimen ID and compiled museum package."""

import argparse
import csv
import hashlib
import json
from pathlib import Path


def input_fixtures(repo):
    folder = repo / "docs/evidence/m3-android-input"
    build = json.loads((folder / "build.json").read_bytes())
    runs = {}
    for mode in ("keys", "candidate-bar", "inline"):
        path = folder / mode / "result.json"
        raw = path.read_bytes()
        run = json.loads(raw)
        if not run["passed"] or run["apkSha256"] != build["apkSha256"]:
            raise ValueError(f"{mode}: #48 I02 fixture did not pass on its recorded APK")
        runs[mode] = {"report": path.relative_to(repo).as_posix(), "sha256": hashlib.sha256(raw).hexdigest(),
                      "observations": len(run["steps"]), "ime": run["ime"]}
    return {"fixture_commit": build["fixtureRevision"], "apk_sha256": build["apkSha256"], "runs": runs}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("behavior", type=Path, help="behavior_museum.py report.json")
    parser.add_argument("visual", type=Path, help="directory of visual_museum.py per-ID reports")
    parser.add_argument("output", type=Path)
    parser.add_argument("--stages", type=Path, help="L04/H01/H02 native_stages.py report")
    parser.add_argument("--android", type=Path, help="I02/E04 exported museum result from behavior_museum_android.py")
    parser.add_argument("--supplement", action="append", type=Path, default=[],
                        help="A later behavior run of selected IDs, in chronological order")
    args = parser.parse_args()
    behavior = json.loads(args.behavior.read_bytes())
    digest = behavior["package_sha256"]
    stages = json.loads(args.stages.read_bytes()) if args.stages else {}
    if stages and (stages["package_sha256"] != digest or stages["standardGodot"]["errors"]
                   or not {"H01", "H02", "L04"} <= stages["standardGodot"].keys()):
        raise ValueError("Stage replay used a different package or recorded a host error")
    android = json.loads(args.android.read_bytes()) if args.android else {}
    if android and (not android["passed"] or android["package_sha256"] != digest):
        raise ValueError("Android replay failed or used a different museum package")
    observations = {i: (r, behavior["commit"]) for i, r in behavior["specimens"].items()}
    for path in args.supplement:
        replay = json.loads(path.read_bytes())
        if replay["package_sha256"] != digest or replay["catalog"] != behavior["catalog"]:
            raise ValueError(f"{path}: behavior rerun used a different catalog or package")
        observations.update({i: (r, replay["commit"]) for i, r in replay["specimens"].items()})
    with Path(__file__).with_name("specimens.tsv").open(encoding="utf-8") as f:
        catalog = list(csv.DictReader(f, delimiter="\t"))
    repo = Path(__file__).resolve().parents[2]
    fixtures = repo / "tests/consumer/museum"
    cases = json.loads((fixtures / "cases.json").read_bytes())
    for path in (fixtures / "cases").glob("*.json"):
        cases.setdefault(path.stem, []).extend(json.loads(path.read_bytes()))
    baseline = json.loads((repo / "docs/evidence/m2-museum/version8.json").read_bytes())
    rows = {}
    for specimen in catalog:
        id_ = specimen["id"]
        source = behavior["catalog"][id_]
        issue = 47 if id_[0] in "LICHE" else 46
        if source["issue"] != issue or source["legacy"] != specimen["legacy"]:
            raise ValueError(f"{id_}: catalog ownership or M2 association changed")
        steps = cases.get(id_, [])
        if source["m2_steps"] != len(steps):
            raise ValueError(f"{id_}: original step count changed")
        row = {"issue": issue, "legacy": specimen["legacy"], "action": specimen["action"],
               "expected": specimen["expected"], "m2_steps": len(steps),
               "m2_observations": sum(len(s["checks"]) for s in steps)}
        if issue == 46:
            data = json.loads((args.visual / f"{id_}.json").read_bytes())
            if (data["id"], data["package_sha256"]) != (id_, digest):
                raise ValueError(f"{id_}: visual run used a different specimen or package")
            row.update(commit=data["commit"], godot=data["godot"]["status"], chromium=data["chromium"]["status"])
        else:
            data, commit = observations[id_]
            row.update(commit=commit, godot=data["godot_status"], chromium=data["chromium_status"])
            if id_ in ("H01", "H02", "L04") and stages:
                row["stage_probe"] = True
            if id_ in ("E04", "I02") and android:
                pages = {"I02"} if id_ == "I02" else {"home", "E04"}
                checkpoints = [n for n, state in android["steps"].items() if state["page"] in pages]
                if not checkpoints or any(android["steps"][n]["package_sha256"] != digest for n in checkpoints):
                    raise ValueError(f"{id_}: missing or mismatched Android device readings")
                row["android"] = {"commit": android["commit"], "apk_sha256": android["apk_sha256"],
                                  "checkpoints": checkpoints}
            if id_ == "I02":
                row["android_input_fixtures"] = input_fixtures(repo)
        rows[id_] = row
    counts = (len(rows), len(cases), sum(r["m2_steps"] for r in rows.values()),
              sum(r["m2_observations"] for r in rows.values()))
    desktop = baseline["desktop"]
    if counts != (baseline["engineering"]["catalogPages"], desktop["scenarios"], desktop["steps"], desktop["observations"]):
        raise ValueError(f"M2 version 8 catalog/scenarios/steps/observations mismatch: {counts}")
    totals = dict(zip(("catalog", "m2_scenarios", "m2_steps", "m2_observations"), counts, strict=True))
    args.output.write_text(json.dumps({"package_sha256": digest, "totals": totals, "specimens": rows}, ensure_ascii=False, indent=2)
                           + "\n", encoding="utf-8", newline="\n")
    return int(any(r[h] != "pass" for r in rows.values() for h in ("godot", "chromium")))


if __name__ == "__main__":
    raise SystemExit(main())
