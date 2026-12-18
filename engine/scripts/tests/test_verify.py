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
