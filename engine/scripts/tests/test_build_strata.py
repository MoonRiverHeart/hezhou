"""Windows normalizes environment keys to uppercase before os.environ.copy()."""
import os
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import build_strata


class StandaloneEnvironment(unittest.TestCase):
    def test_windows_validation_uses_only_system_path(self):
        environment = {
            "SYSTEMROOT": r"C:\Windows",
            "PATH": "build-tools",
            "MONO_PATH": "mono-sdk",
            "HEZHOU_VOXEL_REPLAY": "old.json",
        }
        with patch.object(build_strata, "WINDOWS", True), patch.dict(os.environ, environment, clear=True):
            child = build_strata.clean_env(Path("user"))
            self.assertEqual(child["PATH"], str(Path(environment["SYSTEMROOT"]) / "System32"))
            self.assertNotIn("MONO_PATH", child)
            self.assertNotIn("HEZHOU_VOXEL_REPLAY", child)
            self.assertEqual(child["LOCALAPPDATA"], "user")
            self.assertEqual(os.environ["PATH"], "build-tools")
