"""Exercise the installer on an isolated tiny payload, including archive modes."""
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path


@unittest.skipUnless(shutil.which("dpkg-deb"), "requires Debian archive tools")
class DebPayloadTest(unittest.TestCase):
    def test_installed_editor_contains_workflow_resources_and_executables(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            builder = root / "installer/linux/build_deb.py"
            builder.parent.mkdir(parents=True)
            shutil.copyfile(Path(__file__).with_name(builder.name), builder)
            engine = root / "engine"
            engine.mkdir()
            (engine / "Cargo.toml").write_text('[workspace.package]\nversion = "1.2.3"\n')
            resources = [
                "templates/empty-3d/template.json", "packages/registry/sample/package.json",
                "plugins/sample/plugin.json", "scripts/bin/Mono/EditorScript.dll",
                "fonts/HarmonyOS_Sans_SC.ttf", "assets/icons/cube.svg",
                "scripts/editor-sources.rsp", "scripts/EditorScript.cs",
            ]
            programs = ["mono_editor_demo", "hezhou-player"]
            mono = root / "mono"
            for path in [engine / name for name in resources] + [
                engine / "target/release" / name for name in programs
            ] + [
                mono / "etc/mono/config", mono / "lib/libmono-native.so",
                mono / "lib/libMonoPosixHelper.so",
                mono / "bin/mono", mono / "lib/libmonosgen-2.0.so.1",
                mono / "lib/mono/4.5/mscorlib.dll", mono / "lib/mono/4.5/mcs.exe",
            ]:
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_bytes(b"fixture")
            cmd = [sys.executable, str(builder), "--mono-root", str(mono)]
            self.assertEqual(subprocess.check_output(cmd + ["--print-version"], text=True).strip(), "1.2.3")
            self.assertFalse((root / "dist").exists())
            subprocess.run(cmd, check=True)
            deb = root / "dist/hezhou-editor_1.2.3_amd64.deb"
            deps = subprocess.check_output(["dpkg-deb", "-f", deb, "Depends"], text=True)
            self.assertIn("libstdc++6", deps.split(", "))
            dest = root / "unpacked"
            subprocess.run(["dpkg-deb", "-x", deb, dest], check=True)
            app = dest / "opt/hezhou/editor"
            for name in resources:
                self.assertEqual((app / name).read_bytes(), b"fixture")
            for name in ["etc/mono/config", "lib/libmono-native.so", "lib/libMonoPosixHelper.so"]:
                self.assertEqual((app / "runtime/mono" / name).read_bytes(), b"fixture")
            for name in programs + ["runtime/mono/bin/mono", "runtime/mono/bin/mcs"]:
                self.assertEqual((app / name).stat().st_mode & 0o777, 0o755)
            (mono / "etc/mono/config").unlink()
            failure = subprocess.run(cmd, capture_output=True, text=True)
            self.assertNotEqual(failure.returncode, 0)
            self.assertIn("Incomplete Mono SDK", failure.stderr)
            (engine / "target/release/hezhou-player").unlink()
            failure = subprocess.run(cmd, capture_output=True, text=True)
            self.assertNotEqual(failure.returncode, 0)
            self.assertIn("Player not found", failure.stderr)


if __name__ == "__main__":
    unittest.main()
