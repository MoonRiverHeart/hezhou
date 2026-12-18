"""Package the native Strata Valley player. Run from engine/ after a standalone release build."""
import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

ENGINE = Path(__file__).resolve().parents[1]
DEMO = ENGINE / "player/demos/strata-valley"
WINDOWS = os.name == "nt"
TARGET = "windows" if WINDOWS else "linux"
EXT = ".exe" if WINDOWS else ""
GAME = "strata-valley" + EXT


def clean_env(temp):
    env = os.environ.copy()
    for key in list(env):
        if key.startswith(("MONO_", "HEZHOU_")):
            del env[key]
    env.update(LOCALAPPDATA=str(temp), XDG_DATA_HOME=str(temp))
    if WINDOWS:
        env["PATH"] = str(Path(os.environ["SYSTEMROOT"]) / "System32")
    return env


def package(dest, bins):
    config = json.loads((DEMO / "build-config.json").read_text(encoding="utf-8"))
    config["target"] = TARGET
    with tempfile.TemporaryDirectory() as directory:
        stage = Path(directory)
        settings = stage / "settings.json"
        settings.write_text(json.dumps(config, ensure_ascii=False), encoding="utf-8")
        fonts = stage / "runtime/fonts"
        fonts.mkdir(parents=True)
        shutil.copy2(ENGINE / "fonts/HarmonyOS_Sans_SC.ttf", fonts)
        subprocess.run([
            bins / ("hezhou-player-build" + EXT), "--config", settings,
            "--cook", DEMO / "cooked/cook_manifest.json", "--runtime-dir", fonts.parent,
            "--target", TARGET, "--exe", bins / ("hezhou-player" + EXT),
            "--build-out", stage / "build",
        ], check=True)
        game = stage / "build" / TARGET
        # Archives can drop empty directories. Player validates the scripts root.
        (game / "scripts/README.txt").write_text("Native game. No managed scripts required.\n")
        instructions = (DEMO / "README.txt").read_text(encoding="utf-8")
        if WINDOWS:
            for dll in ("vcruntime140.dll", "vcruntime140_1.dll", "msvcp140.dll"):
                source = Path(os.environ["SYSTEMROOT"]) / "System32" / dll
                if source.is_file():
                    shutil.copy2(source, game)
        else:
            instructions = instructions.replace("双击 strata-valley.exe", "运行 ./strata-valley")
            instructions = instructions.replace("64 位 Windows", "Linux x86_64")
            instructions = instructions.replace(r"%LOCALAPPDATA%\Hezhou\stratalab\saves",
                                                "~/.local/share/hezhou/stratalab/saves")
            instructions = instructions.replace(r"%LOCALAPPDATA%\Hezhou\stratalab\logs",
                                                "~/.local/share/hezhou/stratalab/logs")
        (game / "README.txt").write_text(instructions, encoding="utf-8-sig")
        # No --player-root and an unrelated working directory, like Explorer.
        subprocess.run([game / GAME, "--validate"], cwd=stage, env=clean_env(stage / "user"),
                       check=True, timeout=45)
        shutil.copytree(game, dest)
        print("Validated package", dest)


def replay(game, output):
    """Run with no arguments from a relocated directory. Never ship the test ICD."""
    output.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as directory:
        temp = Path(directory)
        copy = temp / "独立游戏 Strata Valley"
        shutil.copytree(game, copy)
        env = clean_env(output)
        if WINDOWS:
            # Hosted runners have no physical GPU. Use the installed browser's
            # x64 SwiftShader Vulkan implementation in this disposable copy only.
            for var in ("PROGRAMFILES", "PROGRAMFILES(X86)"):
                root = Path(os.environ[var])
                candidates = (root / "Google/Chrome/Application", root / "Microsoft/Edge/Application")
                for browser in candidates:
                    for driver in browser.glob("*/vk_swiftshader.dll"):
                        with driver.open("rb") as f:
                            f.seek(60)
                            f.seek(int.from_bytes(f.read(4), "little") + 4)
                            if f.read(2) == b"\x64\x86":
                                shutil.copy2(driver, copy / "vulkan-1.dll")
                                print("Using test driver", driver)
                                break
                    if (copy / "vulkan-1.dll").is_file():
                        break
                if (copy / "vulkan-1.dll").is_file():
                    break
            else:
                raise RuntimeError("No x64 SwiftShader driver on this runner")
        env.update(HEZHOU_PLAYER_WINDOW_FRAMES="45",
                   HEZHOU_VOXEL_REPLAY=str(ENGINE / "player/tests/fixtures/voxel-replay.json"),
                   HEZHOU_VOXEL_CAPTURE_DIR=str(output / "images"))
        with (output / "console.log").open("wb") as log:
            process = subprocess.run([copy / GAME], cwd=temp, env=env, stdout=log,
                                     stderr=subprocess.STDOUT, timeout=180)
        for log in copy.rglob("*.log"):
            shutil.copy2(log, output / log.name)
        process.check_returncode()
        log = next(output.rglob("player.log")).read_text(encoding="utf-8")
        frames = [json.loads(row.split("voxel ", 1)[1]) for row in log.splitlines()
                  if "voxel {" in row]
        if ([f["frame"] for f in frames] != list(range(1, 46))
                or not frames[7]["inventory"] == frames[9]["inventory"] != frames[8]["inventory"]
                or frames[0]["position"] == frames[-1]["position"]):
            raise RuntimeError("Movement or inventory replay failed")
        for n in (1, 8, 30, 45):
            png = output / "images" / f"voxel-{n:04d}.png"
            if not png.read_bytes().startswith(b"\x89PNG\r\n\x1a\n"):
                raise RuntimeError(f"Invalid capture {png}")
        print("Verified standalone launch, 45 frames, save/load, movement and 4 captures")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out", type=Path, required=True, help="New folder for the complete game")
    parser.add_argument("--bin-dir", type=Path, default=ENGINE / "target/release")
    parser.add_argument("--replay-only", type=Path, metavar="LOG_DIR",
                        help="Run the built package on a CI host and keep diagnostics")
    args = parser.parse_args()
    if args.replay_only:
        replay(args.out.resolve(), args.replay_only.resolve())
    else:
        package(args.out.resolve(), args.bin_dir.resolve())
