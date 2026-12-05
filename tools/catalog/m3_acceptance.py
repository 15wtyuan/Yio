#!/usr/bin/env python3
"""Join the per-platform 70-item indexes of one integration commit into one table.

Each input is an m3_museum.py output for one platform, given as `platform=path`.
All of them must replay the same compiled museum package against the same catalog
and the same commit. The joined file keeps every specimen's M2 steps and
observations next to what each platform's standard Godot game and its Chromium
measured, so the dual-platform record can be checked without opening each report.

    python tools/catalog/m3_acceptance.py target/museum-70.json windows=target/windows.json \
        linux=target/linux.json --table target/museum-70.md
"""

import argparse
import json
from pathlib import Path

GROUPS = (("S", "结构与样式"), ("L", "布局与适配"), ("P", "图像与绘制"), ("T", "文字"), ("I", "输入与控件"),
          ("C", "组件与动态数据"), ("A", "动画与合成"), ("H", "宿主与世界 UI"), ("E", "工程与平台读数"))
SHARED = ("issue", "legacy", "m2_steps", "m2_observations")
HOSTS = ("godot", "chromium")


def table(commit, package, totals, platforms, specimens):
    names = list(platforms)
    lines = [f"被测提交 `{commit[:12]}`，页面包 SHA-256 `{package[:16]}`。{totals['catalog']} 项对应 M2 的 {totals['m2_scenarios']} 组场景、"
             f"{totals['m2_steps']} 步操作、{totals['m2_observations']} 个观测点。", "",
             "| 编号 | M2 步 / 观测 | " + " | ".join(f"{platform} Godot | {platform} Chromium" for platform in names) + " |",
             "| --- | ---: | " + " | ".join("--- | ---" for _ in names)]
    for id_, row in specimens.items():
        cells = ["通过" if row[platform][host] == "pass" else row[platform][host]
                 for platform in names for host in HOSTS]
        lines.append(f"| {id_} | {row['m2_steps']} / {row['m2_observations']} | " + " | ".join(cells) + " |")
    lines += ["", "| 组 | 项数 | 其中带 M2 逐步场景 | M2 步 | M2 观测 | " + " | ".join(f"{platform} 双端通过" for platform in names) + " |",
              "| --- | ---: | ---: | ---: | ---: | " + " | ".join("---:" for _ in names)]
    for letter, title in GROUPS:
        rows = [row for id_, row in specimens.items() if id_.startswith(letter)]
        if not rows:
            continue
        passed = [sum(all(row[platform][host] == "pass" for host in HOSTS) for row in rows) for platform in names]
        lines.append(f"| {title} | {len(rows)} | {sum(r['m2_steps'] > 0 for r in rows)} | {sum(r['m2_steps'] for r in rows)} | "
                     f"{sum(r['m2_observations'] for r in rows)} | " + " | ".join(map(str, passed)) + " |")
    rows = list(specimens.values())
    passed = [sum(all(row[platform][host] == "pass" for host in HOSTS) for row in rows) for platform in names]
    lines.append(f"| 合计 | {len(rows)} | {sum(r['m2_steps'] > 0 for r in rows)} | {sum(r['m2_steps'] for r in rows)} | "
                 f"{sum(r['m2_observations'] for r in rows)} | " + " | ".join(map(str, passed)) + " |")
    return "\n".join(lines) + "\n"


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("output", type=Path)
    parser.add_argument("platform", nargs="+", help="platform=path to an m3_museum.py output")
    parser.add_argument("--table", type=Path, help="also write the joined result as a Markdown table")
    args = parser.parse_args()
    indexes = {}
    for item in args.platform:
        platform, _, path = item.partition("=")
        if not path or platform in indexes or not Path(path).is_file():
            parser.error(f"{item}: expected an unused platform name and the path to its index")
        indexes[platform] = json.loads(Path(path).read_bytes())
    first = next(iter(indexes.values()))
    for platform, index in indexes.items():
        if (index["package_sha256"] != first["package_sha256"] or index["totals"] != first["totals"]
                or index["specimens"].keys() != first["specimens"].keys()):
            raise ValueError(f"{platform}: a different museum package, catalog or M2 baseline")
    commits = {row["commit"] for index in indexes.values() for row in index["specimens"].values()}
    if len(commits) != 1:
        raise ValueError(f"not one integration commit: {sorted(commits)}")
    commit = commits.pop()
    specimens = {}
    for id_, row in first["specimens"].items():
        joined = {key: row[key] for key in SHARED}
        for platform, index in indexes.items():
            other = index["specimens"][id_]
            if any(other[key] != row[key] for key in SHARED) or other["commit"] != commit:
                raise ValueError(f"{platform}/{id_}: a different specimen, M2 association or commit")
            joined[platform] = {host: other[host] for host in HOSTS}
            # The stage and device probes ran where their hardware was; keep them with that platform.
            joined[platform].update({key: other[key] for key in ("stage_probe", "android") if key in other})
        specimens[id_] = joined
    result = {"commit": commit, "package_sha256": first["package_sha256"], "totals": first["totals"],
              "platforms": list(indexes), "specimens": specimens}
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(result, ensure_ascii=False, indent=2) + "\n", encoding="utf-8", newline="\n")
    if args.table:
        args.table.parent.mkdir(parents=True, exist_ok=True)
        args.table.write_text(table(commit, first["package_sha256"], first["totals"], indexes, specimens), encoding="utf-8", newline="\n")
    return int(any(row[platform][host] != "pass" for row in specimens.values() for platform in indexes for host in HOSTS))


if __name__ == "__main__":
    raise SystemExit(main())
