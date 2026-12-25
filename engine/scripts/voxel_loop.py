#!/usr/bin/env python3
"""Drive a real Editor via loopback MCP, then verify the exported voxel game."""
import argparse
import contextlib
import http.client
import json
import os
from pathlib import Path
import shutil
import socket
import subprocess
import tempfile
import time

from check_visual import sample_frame

ENGINE = Path(__file__).resolve().parents[1]
WINDOWS = os.name == "nt"
EXT = ".exe" if WINDOWS else ""
HOST = "127.0.0.1"


def require(ok, message):
    if not ok:
        raise RuntimeError(message)


class Client:
    """An HTTP MCP session. Do not retry mutations after transport errors."""

    def __init__(self, port, output):
        self.port, self.output = port, output
        self.number, self.headers = 0, {
            "Content-Type": "application/json",
            "Accept": "application/json, text/event-stream",
        }

    def rpc(self, method, params, notify=False):
        self.number += 1
        body = {"jsonrpc": "2.0", "method": method, "params": params}
        if not notify:
            body["id"] = self.number
        with contextlib.closing(http.client.HTTPConnection(HOST, self.port, timeout=120)) as connection:
            connection.request("POST", "/mcp", json.dumps(body), self.headers)
            reply = connection.getresponse()
            require(200 <= reply.status < 300, f"{method} HTTP {reply.status} {reply.reason}")
            if sid := reply.getheader("Mcp-Session-Id"):
                self.headers["Mcp-Session-Id"] = sid
            if notify:
                return
            if "text/event-stream" in reply.getheader("Content-Type", ""):
                for line in reply:
                    if not line.startswith(b"data:") or not line[5:].strip():
                        continue
                    data = json.loads(line[5:])
                    if data.get("id") == self.number:
                        return data
                raise RuntimeError(f"{method} response stream ended early")
            return json.loads(reply.read())

    def start(self):
        result = self.rpc("initialize", {
            "protocolVersion": "2025-06-18",
            "clientInfo": {"name": "hezhou-voxel-loop", "version": "1.0"},
            "capabilities": {},
        })["result"]
        self.headers["MCP-Protocol-Version"] = result["protocolVersion"]
        self.rpc("notifications/initialized", {}, notify=True)
        tools = self.rpc("tools/list", {})["result"]["tools"]
        (self.output / "tools.json").write_text(json.dumps(tools, ensure_ascii=False, indent=2), encoding="utf-8")
        self.tools = {tool["name"] for tool in tools}

    def call(self, name, /, expect_error=False, **args):
        require(name in self.tools, f"Missing tool {name}")
        data = self.rpc("tools/call", {"name": name, "arguments": args})
        result = data.get("result", {})
        problem = data.get("error") or (result.get("isError") and result.get("content"))
        payload = result.get("structuredContent")
        if payload is None and not problem:
            text = result["content"][0]["text"]
            try:
                payload = json.loads(text)
            except json.JSONDecodeError:
                payload = text
        with (self.output / "actions.jsonl").open("a", encoding="utf-8") as log:
            log.write(json.dumps({"id": self.number, "tool": name, "args": args,
                                  "error": problem or None, "result": payload}, ensure_ascii=False) + "\n")
        print(f"{self.number:02d} {name} {'rejected' if problem else 'ok'}", flush=True)
        require(bool(problem) == expect_error, f"{name} unexpected result {str(problem or payload)[:800]}")
        return payload


def check_pixels(path):
    frame = sample_frame(path)
    # Exclude chrome, the inspector, the hotbar and the frame counter.
    roi = b"".join(row[300:660] for row in frame[30:113])
    require(len(set(roi)) > 40 and max(roi) - min(roi) > 60, f"Blank viewport in {path.name}")
    return roi


def changed(a, b):
    return sum(abs(x - y) > 12 for x, y in zip(a, b))


def shelter():
    """Build a timber waystation. The opening leaves the spawn ray unobstructed."""
    blocks = {}
    for x in range(-3, 4):
        for z in range(-6, -2):
            if abs(x) == 2 and z in (-6, -3):
                for y in range(7, 11):
                    blocks[x, y, z] = 8 if y == 7 else 4
            if abs(x) == 2 or z == -6 and abs(x) >= 1:
                blocks[x, 7, z] = 8
            blocks[x, 10 + (3 - abs(x)) // 2, z] = 7 if abs(x) < 3 else 4
    for z in (-6, -3):
        for x in range(-2, 3):
            blocks[x, 10, z] = 4
    return blocks


def press(shortcut_pid, key):
    subprocess.run(["xdotool", "search", "--onlyvisible", "--all", "--pid", str(shortcut_pid), "--name", ".*",
                    "windowfocus", "--sync", "key", "--clearmodifiers", key],
                   timeout=10, check=True)


def check_entity_history(call, workspace, pid):
    name = "HistoryLab"
    call("project_from_template", template_id="action-sandbox", name=name, discard_changes=True)
    before = call("list_entities")["entities"]
    require(any(e["name"] == "Sun" and e["entity_type"] == "Light" for e in before),
            "AI cannot identify the sun by its component")
    cube = next(entity for entity in before if entity["name"] == "Cube")
    call("remove_entity", entity_id=cube["id"])
    call("remove_entity", entity_id=cube["id"], expect_error=True)
    require(len(call("list_entities")["entities"]) == len(before) - 1, "Delete mismatch")
    require(call("editor_status")["project"]["entity_count"] == len(before) - 1, "Stale live count")
    press(pid, "ctrl+z")
    for _ in range(30):
        if len(call("list_entities")["entities"]) == len(before):
            break
        time.sleep(0.05)
    else:
        raise RuntimeError("Cannot undo removal of a scripted entity")
    call("project_save")
    doc = json.loads((workspace / name / "project.json").read_text(encoding="utf-8"))
    restored = next(entity for entity in doc["entities"] if entity["name"] == "Cube")
    require(restored["scripts"][0]["class_name"] == "RotatingEntity", "Script binding lost on undo")


def author(client, workspace, name, shortcut_pid=None):
    call = client.call
    require(Path(call("editor_status")["workspace"]).resolve() == workspace.resolve(), "Wrong workspace")
    if shortcut_pid is not None:
        check_entity_history(call, workspace, shortcut_pid)
    template = dict(template_id="voxel-sandbox", name=name, discard_changes=True)
    call("project_from_template", **template)
    call("project_from_template", expect_error=True, **template)
    call("project_open", name=name, discard_changes=False, expect_error=True)
    cells = shelter()
    points = list(cells)
    initial = call("voxel_inspect", cells=points)
    require(initial["mode"] == "edit" and initial["seed"] == 117, "Template world not active")
    require(len(initial["cells"]) == len(points), "Cell query incomplete")
    hit = call("voxel_raycast", origin=[0.5, 18., -3.5], direction=[0, -1, 0])
    require([hit["x"], hit["y"], hit["z"]] == [0, 6, -4], "Wrong block under crosshair")

    def capture(label):
        filename = name + "-" + label + ".png"
        call("capture_screenshot", path=filename)
        return check_pixels(workspace / filename)

    before = capture("terrain")
    rev = initial["revision"]
    edits = [{"cell": c["cell"], "block": cells[tuple(c["cell"])], "expected": c["block"]}
             for c in initial["cells"]]
    bad = [{"cell": [0, 999, 0], "block": 7}]
    call("voxel_edit", expected_revision=rev, edits=edits + bad, expect_error=True)
    preview = call("voxel_edit", expected_revision=rev, edits=edits, dry_run=True)
    require(preview["changed"] > 20 and preview["revision"] == rev, "Invalid edit preview")
    require(call("voxel_inspect", cells=points)["cells"] == initial["cells"], "Mutation before commit")
    edit = call("voxel_edit", expected_revision=rev, edits=edits)
    call("voxel_edit", expected_revision=rev, edits=edits, expect_error=True)
    undo = call("voxel_history", action="undo", expected_revision=edit["revision"])
    require(call("voxel_inspect", cells=points)["cells"] == initial["cells"], "Undo mismatch")
    redo = call("voxel_history", action="redo", expected_revision=undo["revision"])
    after = capture("shelter")
    require(changed(before, after) > 100, "Editor image did not reflect the shelter")
    if shortcut_pid is not None:
        def shortcut(key, expected):
            press(shortcut_pid, key)
            for _ in range(30):
                state = call("voxel_inspect", cells=points)
                if [entry["block"] for entry in state["cells"]] == expected:
                    return state
                time.sleep(0.05)
            raise RuntimeError(f"{key} did not restore the expected blocks")

        call("voxel_edit", expected_revision=rev, edits=edits, expect_error=True)
        call("voxel_edit", expected_revision=redo["revision"], edits=bad, expect_error=True)
        shortcut("ctrl+z", [entry["block"] for entry in initial["cells"]])
        redo = shortcut("ctrl+y", list(cells.values()))
    camera = dict(yaw=-0.48, pitch=0.33, distance=11.5, target=[0.5, 8.6, -4.5])
    call("set_camera", **camera)
    call("voxel_inspect")
    angled = capture("orbit")
    require(changed(after, angled) > 1000, "Agent camera reset before capture")
    play = call("voxel_play", action="begin", expected_revision=redo["revision"])
    call("set_camera", **camera, expect_error=True)
    call("project_save", expect_error=True)
    for action in ({"mine": True}, {"place": True}, {"craft": 7}, {"jump": True, "forward": 1.0}):
        play = call("voxel_play", action="step", expected_revision=play["revision"],
                    input=action, ticks=6)
        require(play["actions"].get(next(iter(action))) is True, f"Action failed {play['actions']}")
    capture("preview")
    reset = call("voxel_play", action="reset", expected_revision=play["revision"])
    require(reset["avatar"] == redo["avatar"], "Play leaked into authoring")
    call("project_save")
    call("project_open", name=name, discard_changes=True)
    saved = call("voxel_inspect", cells=points)
    require([entry["block"] for entry in saved["cells"]] == list(cells.values()), "Reload mismatch")
    require(saved["avatar"] == initial["avatar"], "Player checkpoint leaked into saved scene")
    capture("reopened")
    call("project_build")
    for _ in range(120):
        status = call("project_build_status")
        if status["status"] not in ("queued", "building"):
            break
        time.sleep(0.25)
    require(status["status"] == "succeeded", f"Export failed {status}")
    product = workspace / name / "exports" / name / ("windows" if WINDOWS else "linux")
    manifest = json.loads((product / "manifest.json").read_text(encoding="utf-8"))
    packed = product / "assets" / manifest["start_scene"]
    world = json.loads(packed.read_text(encoding="utf-8"))["voxel"]["world"]
    require(len(world["edits"]) == edit["changed"], "Wrong exported scene")
    return product, {"edits": edit["changed"], "changed_samples": changed(before, after)}


def replay(product, output, env):
    capture = output / "captures"
    logs = output / "logs"
    game = product / ("strata-valley" + EXT)
    with (output / "player.log").open("w") as log:
        subprocess.run([game, "--run", "--host", "window", "--player-root", product, "--log-dir", logs],
                       env=dict(env, HEZHOU_VOXEL_CAPTURE_DIR=str(capture), HEZHOU_PLAYER_WINDOW_FRAMES="45",
                                HEZHOU_VOXEL_REPLAY=str(ENGINE / "player/tests/fixtures/voxel-replay.json")),
                       cwd=output, stdout=log, stderr=subprocess.STDOUT, timeout=180, check=True)
    frames = [json.loads(line.split("voxel ", 1)[1]) for line in
              (logs / "player.log").read_text(encoding="utf-8").splitlines() if 'voxel {' in line]
    require([f["frame"] for f in frames] == list(range(1, 46)), "Incomplete replay")
    require(frames[7]["inventory"] == frames[9]["inventory"] != frames[8]["inventory"], "Save/load mismatch")
    require(frames[0]["position"] != frames[-1]["position"], "Avatar did not move")
    images = [check_pixels(capture / f"voxel-{index:04}.png") for index in (1, 8, 30, 45)]
    require(changed(images[0], images[1]) > 100, "No visible block update")
    return len(frames)


def run(args, out, author_session=author, replay_session=replay, project="StrataLab"):
    stage = out / "session"
    workspace = out / "workspace"
    workspace.mkdir()
    stage.mkdir()
    for sub in ["assets", "templates", "fonts", "packages", "plugins", "scripts", "shaders"]:
        shutil.copytree(ENGINE / sub, stage / sub, ignore=shutil.ignore_patterns("bin", "obj", "__pycache__"))
    dll = stage / "scripts/bin/Mono/EditorScript.dll"
    dll.parent.mkdir(parents=True)
    if args.dll:
        shutil.copy2(args.dll, dll)
    else:
        with (out / "compile.log").open("w") as log:
            subprocess.run(["mcs", "-target:library", "-define:MONO", "-out:bin/Mono/EditorScript.dll",
                            "@editor-sources.rsp"], cwd=stage / "scripts", stdout=log, stderr=subprocess.STDOUT, check=True)
    bins = args.bin_dir.resolve()
    editor = bins / ("mono_editor_demo" + EXT)
    require(editor.is_file() and (bins / ("hezhou-player" + EXT)).is_file(), "Build both Editor and Player first")
    env = dict(os.environ, XDG_DATA_HOME=str(out / "data"), LOCALAPPDATA=str(out / "data"), HEZHOU_MCP_MODE="ffi")
    for key in list(env):
        if key.startswith("HEZHOU_AUTOTEST") or key == "HEZHOU_SCREENSHOT":
            del env[key]
    with socket.socket() as s:
        s.bind((HOST, 0))
        port = s.getsockname()[1]
    stop = out / "stop"
    cmd = [editor, "--ai", "--ai-port", str(port), "--ai-workspace", workspace, "--ai-stop-file", stop]
    with (out / "editor.log").open("w") as log:
        proc = subprocess.Popen(cmd, cwd=stage, env=env, stdout=log, stderr=subprocess.STDOUT)
        try:
            for _ in range(400):
                require(proc.poll() is None, "Editor exited during startup")
                try:
                    with socket.create_connection((HOST, port), timeout=0.3):
                        break
                except OSError:
                    time.sleep(0.15)
            else:
                raise RuntimeError("Editor MCP did not start")
            client = Client(port, out)
            client.start()
            product, summary = author_session(client, workspace, project, proc.pid if args.check_shortcuts else None)
        finally:
            stop.touch()
            try:
                proc.wait(timeout=15)
            except subprocess.TimeoutExpired:
                proc.kill()
                proc.wait()
    require(proc.returncode == 0, f"Editor exited with status {proc.returncode}")
    summary["shortcuts"] = args.check_shortcuts
    summary["frames"] = replay_session(product, out, env)
    summary["ok"] = True
    return summary


def main(author_session=author, replay_session=replay, project="StrataLab", prefix="voxel-", description=__doc__):
    parser = argparse.ArgumentParser(description=description)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--bin-dir", type=Path, default=ENGINE / "target/debug")
    parser.add_argument("--dll", type=Path)
    parser.add_argument("--check-shortcuts", action="store_true", help="Test Ctrl+Z/Y in an isolated X11 display with xdotool")
    parser.add_argument("--rounds", type=int, default=1)
    args = parser.parse_args()
    if args.rounds < 1:
        parser.error("--rounds must be positive")
    args.out.mkdir(parents=True, exist_ok=True)
    for _ in range(args.rounds):
        out = Path(tempfile.mkdtemp(prefix=prefix, dir=args.out.resolve()))
        print(out, flush=True)
        result = {"ok": False}
        try:
            result = run(args, out, author_session, replay_session, project)
        except Exception as error:
            result["error"] = str(error)
            raise
        finally:
            (out / "result.json").write_text(json.dumps(result, ensure_ascii=False, indent=2), encoding="utf-8")
        print(result)


if __name__ == "__main__":
    main()
