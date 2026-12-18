import argparse
from contextlib import redirect_stderr, redirect_stdout
from io import StringIO
import json
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from verify import check_result, plan, Verification


class VerificationTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.report = self.root / "autotest"
        self.report.mkdir()
        (self.report / "DONE").write_text("pass")
        (self.root / "editor.log").write_text("[TestRunner] PASS=2, FAIL=0")
        self.data = dict(mode="Intent Test", steps_total=1, metrics={"frames": 0},
                         steps=[dict(n=1, path="intent.tree_view", success=True)])
        self.save()

    def save(self):
        (self.report / "report.json").write_text(json.dumps(self.data))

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
        self.assertEqual(check_result(self.root, "intent")["startup"], 2)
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
