"""Replay the recorded runs through the load check's verdict. No engine is started.

Run from the repository root with `python tools/test_load_check.py`, or
`python -m unittest tools.test_load_check`.
"""

import copy
import importlib.util
import json
import pathlib
import tempfile
import unittest

REPO = pathlib.Path(__file__).resolve().parents[1]
EVIDENCE = REPO / "docs/evidence/load-check"
SPEC = importlib.util.spec_from_file_location("load_check", pathlib.Path(__file__).with_name("load-check.py"))
load_check = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(load_check)


def recorded(name):
    return json.loads((EVIDENCE / name).read_text(encoding="utf-8"))


def verdict_of(report):
    load_check.summarize(report)
    return report["summary"]["pass"]


class VerdictOfARecordedRun(unittest.TestCase):
    def setUp(self):
        self.report = recorded("dev-1bc1e56.json")
        self.assertTrue(verdict_of(copy.deepcopy(self.report))["all"], "the recorded run is the passing example")

    def test_the_baseline_fails_on_its_pages_but_not_on_commands(self):
        passed = verdict_of(recorded("baseline-bca6b8c.json"))
        self.assertFalse(passed["all"])
        self.assertEqual(passed["failed_commands"], [])
        self.assertTrue(passed["first_screen"])
        self.assertFalse(passed["rounded_drawn"])
        self.assertEqual(passed["specimens"], "0/70")

    def test_every_required_command_must_succeed(self):
        for stage, commands in load_check.REQUIRED_COMMANDS.items():
            for command in commands:
                with self.subTest(command=f"{stage}.{command}"):
                    report = copy.deepcopy(self.report)
                    report["stages"][stage][command]["exit"] = 1
                    passed = verdict_of(report)
                    self.assertFalse(passed["all"])
                    self.assertIn(f"{stage}.{command}", passed["failed_commands"])

    def test_a_stage_that_never_ran_counts_as_failed_commands(self):
        report = copy.deepcopy(self.report)
        del report["stages"]["specimens"]
        self.assertEqual(verdict_of(report)["failed_commands"], ["specimens.check", "specimens.build"])

    def test_a_failed_single_page_build_is_not_a_load_even_if_the_old_entry_loads(self):
        # `yio build GAME main` fails and keeps what the whole-workspace build wrote; the
        # stage then loads, which says nothing about the step that was asked for.
        report = copy.deepcopy(self.report)
        rounded = report["pages"][1]
        build = report["stages"]["rounded"]["build_single"]
        build["exit"] = 1
        rounded["single_page"] = load_check.single_page_result(build, rounded["single_page"]["package"], rounded["single_page"]["load"])
        self.assertTrue(rounded["single_page"]["load"]["loaded"])
        self.assertEqual((rounded["single_page"]["status"], rounded["single_page"]["root_cause"]), ("missing_file", "build_failed"))
        passed = verdict_of(report)
        self.assertFalse(passed["all"])
        self.assertEqual(passed["failed_commands"], ["rounded.build_single"])
        self.assertFalse(passed["rounded_drawn"])

    def test_a_failed_build_leaves_no_loadable_page(self):
        launch = {"exit": 0, "result": {"loaded": True}}
        self.assertEqual(load_check.judge([launch], exists=True, build_exit=1), "missing_file")
        self.assertEqual(load_check.judge([launch], exists=True), "loaded")

    def test_the_browser_must_show_the_rounded_corner(self):
        for change in (lambda rounded: rounded["browser"]["elements"]["swatch"].__setitem__("radius", "0px"),
                       lambda rounded: rounded.__setitem__("browser", {"status": "skipped", "reason": "playwright is not installed"})):
            with self.subTest(change=change):
                report = copy.deepcopy(self.report)
                change(report["pages"][1])
                passed = verdict_of(report)
                self.assertFalse(passed["all"])
                self.assertFalse(passed["browser_rounded"])
                self.assertEqual(passed["failed_commands"], [])

    def test_a_page_that_does_not_load_fails_the_run(self):
        report = copy.deepcopy(self.report)
        report["pages"][3]["status"] = "host_error"
        self.assertFalse(verdict_of(report)["all"])

    def test_whole_build_without_retired_page_json_reports_format_2(self):
        self.assertEqual(load_check.page_format({"entry_format": 3, "binary": "active/ui/main.pkg.bin"}), "格式 2")
        self.assertEqual(load_check.page_format({"entry_format": 3}), "未产出")
        with tempfile.TemporaryDirectory() as tmp:
            game = pathlib.Path(tmp)
            root = game / "yio_resources/generations/build-1"
            (root / "ui").mkdir(parents=True)
            (game / "yio").mkdir()
            (game / "yio/main.json").write_text(json.dumps({"format": 3, "package": "main", "template": "main"}), encoding="utf-8")
            (root / "ui/main.pkg.bin").write_bytes(b"pkg")
            checker = load_check.Check.__new__(load_check.Check)
            checker.game = game
            info = checker.page_package("res://yio/main.json", {"yio/main.json": "abc"}, root)
            self.assertEqual(info["page_format"], 2)
            self.assertEqual(load_check.page_format(info), "格式 2")


class WhichEngineMayRun(unittest.TestCase):
    def test_the_standard_release_of_the_pinned_version_is_accepted(self):
        self.assertIsNone(load_check.engine_problem("4.7.2.stable.official.ed1daf0bf", "4.7.2"))

    def test_the_dotnet_release_of_the_pinned_version_is_rejected_with_a_hint(self):
        problem = load_check.engine_problem("4.7.2.stable.mono.official.ed1daf0bf", "4.7.2")
        self.assertIn(".NET", problem)
        self.assertIn("--godot", problem)

    def test_another_version_is_rejected(self):
        self.assertIn("pins 4.7.2", load_check.engine_problem("4.7.1.stable.official.ed1daf0bf", "4.7.2"))

    def test_an_installed_dotnet_build_does_not_pass_describe_godot(self):
        version = (REPO / ".godot-version").read_text(encoding="utf-8").strip()
        stem = f"Godot_v{version}-stable_mono"
        try:
            owner = pathlib.Path(load_check.git(REPO, "rev-parse", "--git-common-dir").decode().strip()).resolve().parent
        except load_check.Failure:
            owner = REPO
        installed = [root / ".tools/godot" / f"{stem}_win64" / f"{stem}_win64_console.exe" for root in (REPO, owner)]
        installed += [root / ".tools/godot" / f"{stem}_linux_x86_64" / f"{stem}_linux.x86_64" for root in (REPO, owner)]
        engine = next((path for path in installed if path.is_file()), None)
        if engine is None:
            self.skipTest("the .NET engine is not installed here")
        with self.assertRaises(load_check.Failure) as refused:
            load_check.describe_godot(REPO, engine)
        self.assertIn(".NET", str(refused.exception))


if __name__ == "__main__":
    unittest.main()
