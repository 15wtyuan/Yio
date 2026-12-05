"""Replay the recorded entry check through its verdict and exercise the judging rules. No engine is started.

Run from the repository root with `python tools/test_entry_points.py`, or
`python -m unittest tools.test_entry_points`.
"""

import importlib.util
import json
import pathlib
import sys
import tempfile
import unittest

REPO = pathlib.Path(__file__).resolve().parents[1]
EVIDENCE = REPO / "docs/evidence/entry-points"
sys.path.insert(0, str(REPO / "tools/catalog"))
SPEC = importlib.util.spec_from_file_location("entry_points", REPO / "tools/catalog/entry_points.py")
entry_points = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(entry_points)

PASS = 0
LEGAL = {"family": "values", "kind": "legal", "declaration": "width: 10px"}
ILLEGAL = {"family": "values", "kind": "illegal", "declaration": "width: 10", "codes": ["FenceBadCssValue"],
           "where": ("main.html", 2, 12)}
ERROR = ("error", "FenceBadCssValue", "./main.html", 2, 12, "value \"10\" is not valid for CSS property \"width\"")
ELSEWHERE = ("error", "FenceBadCssValue", "./main.html", 4, 27, ERROR[5])
SPRITE = ("error", "SpriteMissingFromAtlas", "icons/missing.png", 1, 1, "missing")
WARNING = ("warning", "FenceDisplayInline", "main.html", 2, 12, "display: inline")
BLOCKED = (1, [ERROR])


def findings(case, **entries):
    """The deviations of one case. Each entry's result is its exit code, or the exit code with its diagnostics;
    `default` is the result of every entry not named."""
    runs = {}
    for name, _ in entry_points.ENTRIES:
        value = entries.get(name, entries.get("default", PASS))
        code, diagnostics = value if isinstance(value, tuple) else (value, [])
        record = {"exit": code}
        if diagnostics:
            record["diagnostics"] = [f"{'E' if d[0] == 'error' else 'w'}:{d[1]}:{d[2]}:{d[3]}:{d[4]}" for d in diagnostics]
        runs[name] = (record, list(diagnostics))
    return entry_points.findings(case, runs, paths=entries.get("paths", {}), kept=entries.get("kept", True))


def every(suffix):
    return [f"{suffix}:{name}" for name, _ in entry_points.ENTRIES]


class WhatCountsAsADeviation(unittest.TestCase):
    def test_a_legal_page_must_pass_every_entry(self):
        self.assertEqual(findings(LEGAL), [])
        self.assertEqual(findings(LEGAL, **{"build": 1}), ["legal-rejected:build"])
        self.assertEqual(findings(LEGAL, default=(0, [WARNING])), [], "a warning is not a rejection")

    def test_an_illegal_page_must_be_blocked_by_every_entry(self):
        self.assertEqual(findings(ILLEGAL, default=BLOCKED), [])
        self.assertEqual(findings(ILLEGAL, default=BLOCKED, **{"check main": PASS, "preview main": PASS}),
                         ["illegal-passed:check main", "illegal-passed:preview main", "single-whole:check main"])

    def test_exit_2_is_an_environment_failure_whatever_the_kind(self):
        for kind in ("legal", "illegal", "ruling"):
            with self.subTest(kind=kind):
                found = findings(dict(ILLEGAL, kind=kind), default=BLOCKED, build=2)
                self.assertIn("environment:build", found)
                self.assertNotIn("illegal-passed:build", found)
                self.assertNotIn("legal-rejected:build", found)

    def test_a_crash_is_never_a_page_the_fence_stopped(self):
        # 101 is a Rust panic; a negative status is a signal on Unix. Neither is a verdict.
        for kind in ("legal", "illegal", "ruling"):
            for status in (101, -11):
                with self.subTest(kind=kind, status=status):
                    self.assertEqual(entry_points.outcome(kind, status), "crashed")
                    self.assertEqual(entry_points.outcome(kind, {"exit": status, "error": "thread 'main' panicked"}), "crashed")
                    found = findings(dict(ILLEGAL, kind=kind), default=BLOCKED, build=status)
                    self.assertIn("crashed:build", found)
                    self.assertNotIn("illegal-blocked:build", found)
        self.assertEqual(entry_points.outcome("illegal", 1), "illegal-blocked", "only exit code 1 is the fence refusing a page")
        self.assertEqual(entry_points.outcome("illegal", 2), "environment")

    def test_a_page_whose_place_is_open_is_only_recorded(self):
        ruling = dict(ILLEGAL, kind="ruling")
        self.assertEqual(findings(ruling, default=BLOCKED), [])
        self.assertEqual(findings(ruling), [])

    def test_blocked_somewhere_else_than_the_declaration_is_misplaced(self):
        self.assertEqual(findings(ILLEGAL, default=(1, [ELSEWHERE])), every("misplaced"))
        self.assertEqual(findings(ILLEGAL, default=(1, [("error", "FenceBadCssValue", "./other.html", 2, 12, ERROR[5])])), every("misplaced"))

    def test_the_dot_slash_of_whole_workspace_paths_is_not_a_difference(self):
        single = ("error", "FenceBadCssValue", "main.html", 2, 12, ERROR[5])
        self.assertEqual(findings(ILLEGAL, default=BLOCKED, **{"check main": (1, [single]), "build main": (1, [single])}), [])

    def test_a_component_file_is_found_by_its_name(self):
        component = ("error", "FenceBadCssValue", "./components/invalid-panel.html", 2, 46, "double is outside the fence")
        case = {"family": "rejected", "kind": "illegal", "declaration": "border: 2px double #ffffff", "hint": "double",
                "where": ("invalid-panel.html", 2, None)}
        self.assertEqual(findings(case, default=(1, [component])), [])
        self.assertEqual(findings(case, default=(1, [("error", "FenceBadCssValue", "./other.html", 2, 46, "double")])), every("misplaced"))

    def test_another_code_does_not_count_as_the_promised_diagnostic(self):
        self.assertEqual(findings(ILLEGAL, default=(1, [("error", "PackError", "./main.html", 2, 12, "other")])), every("misplaced"))

    def test_whole_and_single_must_say_the_same_thing(self):
        missing = {"family": "workspace", "kind": "illegal", "declaration": "img", "codes": ["SpriteMissingFromAtlas"]}
        self.assertEqual(findings(missing, default=(1, [SPRITE]), **{"check main": PASS, "build main": PASS, "preview main": PASS}, kept=False),
                         ["illegal-passed:check main", "illegal-passed:build main", "illegal-passed:preview main",
                          "single-whole:check main", "single-whole:build main", "output-changed"])
        self.assertEqual(findings(LEGAL, default=(0, [WARNING]), **{"check main": PASS}), ["single-whole:check main"])

    def test_output_written_for_a_rejected_page_is_a_deviation(self):
        self.assertEqual(findings(ILLEGAL, default=BLOCKED, kept=False), ["output-changed"])
        self.assertEqual(findings(LEGAL, kept=False), [])
        self.assertEqual(findings(dict(ILLEGAL, kind="ruling"), kept=False), [], "a page every entry accepts may build")

    def test_the_same_page_may_not_take_different_paths(self):
        fence = {"build main": "fence", "build": "fence", "preview main": "fence"}
        self.assertEqual(findings(LEGAL, paths=fence), [])
        self.assertEqual(findings(LEGAL, paths={**fence, "preview main": "legacy"}), ["path-change"])
        self.assertEqual(findings(LEGAL, paths=dict.fromkeys(fence, "legacy")), ["path-change"])

    def test_a_component_warning_must_appear_even_if_all_five_entries_drop_it(self):
        case = dict(LEGAL, warning="w:PreviewDataFillWithoutSim:components/bad-panel.html:1:98")
        self.assertEqual(findings(case), every("missing-warning"))

    def test_every_corner_and_the_fill_must_be_sampled(self):
        pixels = dict.fromkeys(("top_left", "top_right", "bottom_left", "bottom_right"), "182822")
        pixels.update(edge="e5ad60", center="e5ad60")
        self.assertEqual(entry_points.pixel_problems("rounded", pixels, True), [])
        for key in pixels:
            changed = {**pixels, key: "ffffff"}
            self.assertEqual(len(entry_points.pixel_problems("rounded", changed, True)), 1)

    def test_the_verdict_sorts_by_promise_then_exit_code(self):
        warning = {"exit": 0, "diagnostics": ["w:FenceDisplayInline:main.html:2:12"]}
        error = {"exit": 0, "diagnostics": ["E:FenceBadCssValue:main.html:2:12"]}
        self.assertEqual(entry_points.outcome("legal", 0), "legal-passed")
        self.assertEqual(entry_points.outcome("legal", warning), "legal-passed")
        self.assertEqual(entry_points.outcome("legal", error), "legal-rejected")
        self.assertEqual(entry_points.outcome("legal", 1), "legal-rejected")
        self.assertEqual(entry_points.outcome("illegal", 1), "illegal-blocked")
        self.assertEqual(entry_points.outcome("illegal", 0), "illegal-passed")
        self.assertEqual(entry_points.outcome("ruling", 1), "ruling-rejected")
        self.assertEqual(entry_points.outcome("ruling", 0), "ruling-accepted")
        self.assertEqual(entry_points.outcome("legal", 2), "environment")


def a_report(found=(), requested=(), **stages):
    """A report of illegal pages that were all blocked, with the findings and stage results given."""
    cases = []
    for findings_ in found:
        cases.append({"id": f"V{len(cases) + 1:03d}", "family": "values", "kind": "illegal", "declaration": "x",
                      "runs": {name: 1 for name in entry_points.NAMES}, "findings": list(findings_)})
    return {"cases": cases, "requested": list(requested), **stages}


class TheExitCodeOfTheCheck(unittest.TestCase):
    """Review of #54: a run that only found misplaced diagnostics, or only a single-page/whole-workspace split,
    exited 0, and so did a run whose requested Godot never started. Downstream automation took that for a pass."""

    def test_nothing_asked_for_disagreed(self):
        self.assertEqual(entry_points.process_exit(a_report()), 0)
        self.assertEqual(entry_points.process_exit(a_report(requested=["godot"], godot={"status": "measured", "problems": []})), 0)

    def test_install_checks_every_document_and_both_destinations(self):
        docs = {name: dict.fromkeys(("source", ".yio", "addons/yio"), name + "-digest")
                for name in ("fence.md", "使用说明.md")}
        self.assertEqual(entry_points.process_exit(a_report(schema=2, installed_docs=docs)), 0)
        for name in docs:
            for directory in (".yio", "addons/yio"):
                with self.subTest(name=name, directory=directory):
                    stale = {**docs, name: {**docs[name], directory: "stale"}}
                    report = a_report(schema=2, installed_docs=stale)
                    self.assertEqual(entry_points.process_exit(report), 1)
                    self.assertIn(f"{directory}/{name}", entry_points.installed_doc_problems(report)[0])

    def test_new_reports_require_the_installed_docs_and_old_reports_still_replay(self):
        self.assertEqual(entry_points.process_exit(a_report(schema=1)), 0)
        self.assertEqual(entry_points.process_exit(a_report(schema=2)), 1)
        self.assertEqual(entry_points.process_exit(a_report(schema=2, installed_docs={})), 1)

    def test_only_misplaced_diagnostics_exit_1(self):
        self.assertEqual(entry_points.process_exit(a_report([every("misplaced")])), 1)

    def test_only_a_single_whole_split_exits_1(self):
        self.assertEqual(entry_points.process_exit(a_report([["single-whole:check main", "single-whole:build main"]])), 1)

    def test_any_other_finding_exits_1(self):
        for finding in ("legal-rejected:check", "illegal-passed:build main", "environment:build", "crashed:preview main",
                        "output-changed", "path-change"):
            with self.subTest(finding=finding):
                self.assertEqual(entry_points.process_exit(a_report([[finding]])), 1)

    def test_a_stage_that_was_asked_for_and_could_not_run_exits_2(self):
        self.assertEqual(entry_points.process_exit(a_report(requested=["godot"], godot={"status": "failed", "reason": "no Godot"})), 2)
        self.assertEqual(entry_points.process_exit(a_report(requested=["browser"], browser={"status": "skipped", "reason": "no Playwright"})), 2)
        self.assertEqual(entry_points.process_exit(a_report(requested=["godot"])), 2, "a stage that left no result at all")

    def test_a_stage_that_ran_and_found_a_problem_exits_1(self):
        stage = {"status": "measured", "problems": ["默认首屏：整包构建之后没有加载成功"]}
        self.assertEqual(entry_points.process_exit(a_report(requested=["godot"], godot=stage)), 1)

    def test_a_stage_nobody_asked_for_does_not_decide(self):
        self.assertEqual(entry_points.process_exit(a_report(godot={"status": "failed", "reason": "no Godot"})), 0)


class TheStagesThatWereAskedFor(unittest.TestCase):
    """Second review of #54: the Godot stage took today's deviation for the promise, so a correct rejection of the
    missing-sprite page would have failed the check; the browser stage passed a preview in which none of the
    measured nodes existed."""

    def test_the_missing_sprite_page_is_judged_as_the_negative_it_is(self):
        # Today the single-page build lets it through. Once #37 teaches it the whole-workspace checks, both refuse,
        # and then nothing is left to load and nothing to report.
        today = {"whole": 1, "single": 0}
        self.assertEqual(entry_points.built_anyway(today), ["single"])
        self.assertEqual(entry_points.build_problems("missing-sprite", today), ["缺图的页面：单页构建放行了它"])
        fixed = {"whole": 1, "single": 1}
        self.assertEqual(entry_points.built_anyway(fixed), [])
        self.assertEqual(entry_points.build_problems("missing-sprite", fixed), [])
        self.assertEqual(entry_points.build_problems("missing-sprite", {"whole": 0, "single": 1}), ["缺图的页面：整包构建放行了它"])

    def test_a_build_keeps_its_real_exit_status(self):
        # Third review of #54: with the whole-workspace command exiting 2 and the single-page process 101, both were
        # recorded as "refused" and the check exited 0. Only exit code 1 is the fence refusing a page.
        injected = {"whole": 2, "single": 101}
        self.assertEqual(entry_points.build_problems("missing-sprite", injected),
                         ["缺图的页面：整包构建命令或环境错误，不是拦截", "缺图的页面：单页构建异常退出（退出码 101），不是拦截"])
        self.assertEqual(entry_points.built_anyway(injected), [], "nothing was built, so nothing is loaded")
        self.assertEqual(entry_points.build_problems("missing-sprite", {"whole": 1, "single": -11}),
                         ["缺图的页面：单页构建异常退出（退出码 -11），不是拦截"])
        # The first screens have to build: any other status leaves nothing to load, and the problem says why.
        self.assertEqual(entry_points.build_problems("default", {"whole": 0, "single": 0}), [])
        self.assertEqual(entry_points.build_problems("default", {"whole": 1, "single": 101}),
                         ["default：整包构建被围栏拒绝，没有产出可加载的页面", "default：单页构建异常退出（退出码 101），没有产出可加载的页面"])
        # The page every entry must reject before the last good package is looked at.
        labels = {"check": "check", "build": "build"}
        self.assertEqual(entry_points.refusal_problems("x", {"check": 1, "build": 1}, labels), [])
        self.assertEqual(entry_points.refusal_problems("x", {"check": 0, "build": 2}, labels),
                         ["x：check放行了它", "x：build命令或环境错误，不是拦截"])

    def test_the_two_artifacts_of_one_page_are_told_apart(self):
        # Third review of #54: both builds ran, then both launches opened the same entry file, which the single-page
        # build had replaced. A whole-workspace artifact of 160 px and a single-page one of 91 px gave two rows of 91.
        wide = {"elements": {"swatch": [40.0, 90.0, 160.0, 44.0]}}
        narrow = {"elements": {"swatch": [40.0, 90.0, 91.0, 44.0]}}
        self.assertEqual(entry_points.control_problems({"whole": wide, "single": narrow}), [])
        self.assertEqual(entry_points.control_problems({"whole": narrow, "single": narrow}),
                         ["对照页：整包构建之后量到的色块宽是 91.0，应为 160"])
        self.assertEqual(entry_points.control_problems({"whole": None, "single": None}),
                         ["对照页：整包构建之后量到的色块宽是 None，应为 160", "对照页：单页构建之后量到的色块宽是 None，应为 91"])

    def test_one_row_of_the_game_stage_by_its_real_exits_and_readings(self):
        # The rows as the stage writes them. The page is the row's id; the first run of this passed the display
        # name instead and reported today's letting-through as a rejection.
        loaded = {"loaded": True, "elements": {"swatch": [40.0, 90.0, 160.0, 44.0]}}
        today = {"page": "missing-sprite", "exits": {"whole": 1, "single": 0}, "single": {**loaded, "errors": ["Yio: missing atlas sprite"]}}
        self.assertEqual(entry_points.launch_problems(today), ["缺图的页面：单页构建放行了它"])
        injected = {"page": "missing-sprite", "exits": {"whole": 2, "single": 101}, "errors": {"whole": "os error 3", "single": "panicked"}}
        self.assertEqual(entry_points.launch_problems(injected),
                         ["缺图的页面：整包构建命令或环境错误，不是拦截", "缺图的页面：单页构建异常退出（退出码 101），不是拦截"])
        self.assertEqual(entry_points.launch_problems({"page": "default", "exits": {"whole": 0, "single": 0}, "whole": loaded, "single": loaded}), [])
        self.assertEqual(entry_points.launch_problems({"page": "default", "exits": {"whole": 0, "single": 0}, "whole": loaded,
                                                       "single": {"loaded": False, "reason": "missing field", "elements": {}}}),
                         ["default：单页构建之后没有加载成功"])
        wide = {"elements": {"swatch": [40.0, 90.0, 160.0, 44.0]}}
        self.assertEqual(entry_points.launch_problems({"page": entry_points.CONTROL, "exits": {"whole": 0, "single": 0}, "whole": wide, "single": wide}),
                         ["对照页：单页构建之后量到的色块宽是 160.0，应为 91"])
        kept = {"page": "last good", "illegal_exits": {"check": 1, "build": 0}, "illegal_kept_output": True,
                "still_loads": {"loaded": True}}
        self.assertEqual(entry_points.launch_problems(kept), ["last good：build放行了它"])

    def test_a_preview_entry_that_measured_no_node_is_a_problem(self):
        # What Chromium returns for a page with none of the nodes: the keys are there, every reading is null.
        placeholder = {"viewport": [760, 400], "body": {"font": "sans-serif", "lineHeight": "16px"}, "page": None, "title": None, "swatch": None}
        self.assertEqual(entry_points.missing_measurements(placeholder), ["page", "title", "swatch"])
        measured = {"page": {"rect": [0, 0, 760, 400]}, "title": {"rect": [40, 40, 680, 32]}, "swatch": {"rect": [40, 90, 160, 44]}}
        self.assertEqual(entry_points.missing_measurements(measured), [])
        self.assertEqual(entry_points.missing_measurements({**measured, "swatch": {"rect": [40, 90, 160]}}), ["swatch"], "a reading is four numbers")
        self.assertEqual(entry_points.missing_measurements({**measured, "title": None}), ["title"])
        self.assertEqual(entry_points.missing_measurements({"error": "the workbench shows no page"}), ["page", "title", "swatch"])
        self.assertEqual(entry_points.preview_problems([{"page": "placeholder", "file": placeholder, "serve": placeholder}]),
                         ["placeholder：preview 文件没有量到 page、title、swatch", "placeholder：--serve 工作台没有量到 page、title、swatch"])
        self.assertEqual(entry_points.preview_problems([{"page": "default", "file": measured, "serve": measured}]), [])


class TheRecordedRun(unittest.TestCase):
    def setUp(self):
        self.report = json.loads((EVIDENCE / "report.json").read_text(encoding="utf-8"))

    def test_the_recorded_run_exits_1(self):
        self.assertEqual(entry_points.process_exit(self.report), 1)
        self.assertEqual(self.report["requested"], ["browser", "godot"])
        self.assertEqual([self.report[stage]["status"] for stage in self.report["requested"]], ["measured", "measured"])

    def test_the_game_side_of_the_missing_sprite_deviation_is_recorded_as_a_let_through(self):
        godot = self.report["godot"]
        row = next(row for row in godot["launches"] if row["page"] == "missing-sprite")
        self.assertEqual(row["exits"], {"whole": 1, "single": 0}, "today the single-page build lets the page through")
        self.assertIn("single", row, "the game is asked what it does with a package it should never have got")
        self.assertNotIn("whole", row, "a build that refused leaves nothing to load")
        self.assertEqual(godot["problems"], ["缺图的页面：单页构建放行了它"])
        self.assertEqual(self.report["browser"]["problems"], [])

    def test_each_row_of_the_game_loaded_its_own_artifact(self):
        control = next(row for row in self.report["godot"]["launches"] if row["page"] == entry_points.CONTROL)
        self.assertEqual(entry_points.control_problems(control), [])
        self.assertEqual({entry: control[entry]["elements"]["swatch"][2] for entry in ("whole", "single")},
                         {"whole": 160.0, "single": 91.0})

    def test_the_runs_the_review_made_would_not_pass_for_real(self):
        # `--only V250` records five misplaced diagnostics, `--only W07` two single/whole splits.
        for identifier, finding in (("V250", "misplaced"), ("W07", "single-whole")):
            with self.subTest(case=identifier):
                record = next(record for record in self.report["cases"] if record["id"] == identifier)
                self.assertTrue(record["findings"] and all(item.startswith(finding + ":") for item in record["findings"]), record["findings"])
                self.assertEqual(entry_points.process_exit({"cases": [record], "requested": []}), 1)

    def test_the_recorded_summary_is_what_the_verdict_writes(self):
        written = entry_points.summary(self.report).encode("utf-8")
        self.assertEqual((EVIDENCE / "summary.md").read_bytes(), written, "byte for byte, with LF line endings")
        self.assertNotIn(b"\r", (EVIDENCE / "report.json").read_bytes(), "report.json keeps LF line endings")

    def test_every_case_went_through_every_entry(self):
        for record in self.report["cases"]:
            with self.subTest(case=record["id"]):
                self.assertEqual(tuple(record["runs"]), tuple(self.report["entries"]))

    def test_each_row_of_the_table_counts_every_run(self):
        rows = [line for line in entry_points.summary(self.report).splitlines() if line.startswith("| `")]
        self.assertEqual(len(rows), len(self.report["entries"]))
        for row in rows:
            cells = [cell.strip() for cell in row.strip("|").split("|")]
            self.assertEqual(sum(int(cell) for cell in cells[1:]), len(self.report["cases"]), cells[0])

    def test_every_family_is_recorded(self):
        families = {record["family"] for record in self.report["cases"]}
        self.assertTrue({"accepted", "rejected", "radius", "combined", "class", "values", "workspace"} <= families, families)
        self.assertEqual(len({record["id"] for record in self.report["cases"]}), len(self.report["cases"]), "case ids are unique")

    def test_no_environment_failure_was_recorded(self):
        self.assertFalse([record["id"] for record in self.report["cases"] if any("environment" in item for item in record.get("findings", []))])


class FenceParityEvidence(unittest.TestCase):
    def test_fixes_replay_against_the_same_cases_as_the_baseline(self):
        evidence = REPO / "docs/evidence/fence-parity"
        baseline = json.loads((evidence / "baseline.json").read_text(encoding="utf-8"))
        report = json.loads((evidence / "report.json").read_text(encoding="utf-8"))

        self.assertEqual(entry_points.process_exit(baseline), 1)
        self.assertEqual(sum(bool(case.get("findings")) for case in baseline["cases"]), 10)
        self.assertEqual({case["id"] for case in baseline["cases"] if case["kind"] == "ruling"},
                         {case["id"] for case in report["cases"] if case.get("reviewed")})
        self.assertEqual([case["id"] for case in baseline["cases"]], [case["id"] for case in report["cases"]])
        self.assertEqual(len(report["cases"]), 1075)
        for case in report["cases"]:
            self.assertEqual(tuple(case["runs"]), tuple(entry_points.NAMES), case["id"])
        self.assertEqual(report["requested"], ["browser", "godot"])
        self.assertTrue(report["capture"])
        self.assertEqual(entry_points.process_exit(report), 0)
        self.assertEqual((evidence / "summary.md").read_bytes(), entry_points.summary(report).encode("utf-8"))
        checks = report["godot"]["publish_checks"]
        failed = checks["failed_publish_rollback"]
        self.assertEqual(failed["exit"], 2)
        for when in ("before", "after"):
            self.assertTrue(failed[when]["loaded"])
            self.assertEqual(failed[when]["elements"]["swatch"][2], 91)
        for reading in checks["design_parity"].values():
            self.assertEqual(reading["design"], {"w": 320, "h": 200})
            self.assertEqual(reading["match_mode"], "fit-width")
        self.assertEqual(checks["descriptor"], {"without_binary": True, "invalid_reason": "invalid generation in res://yio/main.json"})
        self.assertTrue(all(checks["collection"].values()) and checks["removed_fallbacks"])
        self.assertTrue(checks["single_page_pck"]["pck_loaded"] and checks["single_page_pck"]["loaded"])
        self.assertEqual(checks["single_page_pck"]["swatch_width"], 91)


class BuildPathRecognition(unittest.TestCase):
    def test_whole_build_recognises_format_3_alias_and_rejects_stale_single_page_entry(self):
        with tempfile.TemporaryDirectory() as tmp:
            game = pathlib.Path(tmp)
            gen = game / "yio_resources/generations/build-1"
            (gen / "ui").mkdir(parents=True)
            (game / "yio").mkdir()
            (game / "yio_resources/active.json").write_text(json.dumps({"root": "generations/build-1"}), encoding="utf-8")
            (gen / "ui/main.pkg.bin").write_bytes(b"pkg")

            # A whole build writes a format-3 entry alias alongside ui/main.pkg.bin.
            (game / "yio/main.json").write_text(json.dumps({"format": 3, "package": "main", "template": "main"}), encoding="utf-8")
            self.assertEqual(entry_points.build_path(game, "build"), "fence")

            # A leftover format-2 single-page descriptor must not pass as a whole-build alias.
            (game / "yio/main.json").write_text(json.dumps({"format": 2, "resource_generation": "build-single", "template": "main"}), encoding="utf-8")
            self.assertIsNone(entry_points.build_path(game, "build"))

            # A retired generation page carrying "elements" is still flagged as legacy.
            (game / "yio/main.json").write_text(json.dumps({"format": 3, "package": "main", "template": "main"}), encoding="utf-8")
            (gen / "pages").mkdir()
            (gen / "pages/main.json").write_text(json.dumps({"format": 1, "elements": []}), encoding="utf-8")
            self.assertEqual(entry_points.build_path(game, "build"), "legacy")


if __name__ == "__main__":
    unittest.main()
