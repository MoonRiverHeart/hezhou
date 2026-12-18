import argparse
import base64
from contextlib import redirect_stderr, redirect_stdout
from io import StringIO
import json
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from check_autotest_report import INTENT_CASES, PLANS, main as check_report, validate_steps
from verify import STARTUP_CHECKS, check_result, plan, Verification


class VerificationTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.report = self.root / "autotest"
        self.report.mkdir()
        (self.report / "DONE").write_text("pass")
        self.startup = [f"[TestRunner] PASS: {name} - ok"
                        for name, count in STARTUP_CHECKS.items() for _ in range(count)]
        self.log = self.startup + [f"[TestRunner] PASS={len(self.startup)}, FAIL=0"]
        self.log.extend(f"[IntentTest] PASS {case} - ok" for case in INTENT_CASES)
        self.write_log(self.log)
        (self.report / "ui_tree.txt").write_text("Root")
        (self.report / "final.png").write_bytes(base64.b64decode(
            "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII="))
        self.data = dict(schema="hezhou.autotest.v1", mode="Intent Test", steps_failed=0,
                         metrics={"frames": 0, "max_frame_gap_ms": 0}, telemetry={"errors": 0, "fatal": 0},
                         steps=[dict(n=i, type="Intent", path=case, success=True)
                                for i, case in enumerate(INTENT_CASES, 1)])
        self.save()

    def write_log(self, lines):
        (self.root / "editor.log").write_text("\n".join(lines), encoding="utf-8")

    def save(self):
        count = len(self.data["steps"])
        self.data["steps_total"] = self.data["steps_passed"] = count
        (self.report / "report.json").write_text(json.dumps(self.data), encoding="utf-8-sig")
        (self.report / "summary.txt").write_text(
            f"HZ_AUTOTEST PASS\nmode=Intent Test\nsteps={count} passed={count} failed=0\nframes=0")

    def test_truncated_consistent_report_is_rejected_by_both_entry_points(self):
        self.data["steps"] = self.data["steps"][:1]
        self.save()
        with self.assertRaisesRegex(ValueError, "Intent Test"):
            check_result(self.root, "intent")
        with redirect_stdout(StringIO()):
            self.assertEqual(check_report(str(self.report)), 1)

    def test_wrong_case_id_or_reordered_cases_are_rejected(self):
        first, second = self.data["steps"][:2]
        first["path"], second["path"] = second["path"], first["path"]
        with self.assertRaisesRegex(ValueError, "第 1 步"):
            validate_steps(self.data)
        first["path"] = "intent.unknown"
        with self.assertRaisesRegex(ValueError, "第 1 步"):
            validate_steps(self.data)

    def test_visual_steps_require_named_screenshots_but_random_can_repeat(self):
        kind, cases = PLANS["Visual Check"]
        steps = [dict(n=i, type=kind, path=name, screenshot=f"out\\visual\\{name}.png", success=True)
                 for i, name in enumerate(cases, 1)]
        report = dict(mode="Visual Check", steps_total=len(cases), steps_passed=len(cases),
                      steps_failed=0, steps=steps)
        validate_steps(report)
        steps[2]["screenshot"] = steps[1]["screenshot"]
        with self.assertRaisesRegex(ValueError, "截图"):
            validate_steps(report)
        report["mode"] = "Random Traversal"
        steps[2]["path"] = steps[1]["path"]
        validate_steps(report)

    def test_report_must_match_ordered_log_and_all_startup_groups(self):
        for lines in (self.log[:-1], self.log + self.log[-1:],
                      ["[TestRunner] PASS=1, FAIL=0"],
                      [line.replace("PASS: PlayerBuild", "PASS: Fake") for line in self.log]):
            self.write_log(lines)
            with self.assertRaises(ValueError):
                check_result(self.root, "intent")

    def test_modes_share_a_build_and_require_contract_first(self):
        self.assertEqual(plan(["visual", "intent", "intent"]), ["contract", "build", "intent", "visual"])
        self.assertEqual(plan([]), ["contract", "rust"])

    def test_text_profile_reports_upload_bytes_and_requires_a_sample(self):
        runner = Verification(self.root, argparse.Namespace(cargo_config=None, timeout=5, text_budget_us=507.50))
        runner.run = lambda command: None
        path = self.root / "text.log"
        path.write_text("cold_ms=5.75 median_us=400.21 p95_us=507.50 vertices=5640 batches=1 first_upload_bytes=44676\n")
        result = runner.text()
        self.assertEqual(result["first_upload_bytes"], 44676)
        self.assertEqual(result["median_us"], 400.21)
        runner.options.text_budget_us = 507.49
        with self.assertRaisesRegex(ValueError, "超出预算"):
            runner.text()
        path.write_text("no sample")
        with self.assertRaises(ValueError):
            runner.text()

    def test_checks_mode_and_details_independently_of_done(self):
        self.assertEqual(check_result(self.root, "intent")["startup"], len(self.startup))
        with self.assertRaises(ValueError):
            check_result(self.root, "visual")
        self.data["steps"][0]["success"] = False
        self.save()
        with self.assertRaises(ValueError):
            check_result(self.root, "intent")

    def test_failed_startup_is_not_hidden_by_passing_cases(self):
        (self.root / "editor.log").write_text("[TestRunner] PASS=2, FAIL=1")
        with self.assertRaises(ValueError):
            check_result(self.root, "intent")

    def test_broken_command_stops_dependent_suites_and_writes_report(self):
        runner = Verification(self.root, argparse.Namespace(cargo_config=None, timeout=5))
        runner.contract = lambda: runner.run([sys.executable, "-c", "raise SystemExit(7)"])
        with redirect_stdout(StringIO()), redirect_stderr(StringIO()):
            self.assertEqual(runner.verify(["contract", "build"]), 1)
        results = json.loads((self.root / "results.json").read_text(encoding="utf-8"))
        self.assertEqual(list(results), ["contract"])
        self.assertFalse(results["contract"]["ok"])
