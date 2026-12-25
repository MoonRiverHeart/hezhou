#!/usr/bin/env python3
"""从真实编辑器创建像素关卡，校验鼠标和 AI 的编辑结果，再用独立 Player 通关。"""
import json
import subprocess
import time

from check_visual import sample_frame
from voxel_loop import ENGINE, EXT, WINDOWS, changed, check_pixels, main, press, require

INPUTS = ENGINE / "player/tests/fixtures/pixel-replay.json"


def pointer(pid, *args):
    subprocess.run(["xdotool", "search", "--onlyvisible", "--all", "--pid", str(pid),
                    "--name", ".*", "windowfocus", "--sync", *map(str, args)], check=True, timeout=10)


def author(client, workspace, name, pid):
    call = client.call
    call("project_from_template", template_id="pixel-quest", name=name, discard_changes=True)

    def inspect():
        return call("pixel_inspect")

    def wait_for(predicate, message):
        for _ in range(30):
            time.sleep(0.12)
            state = inspect()
            if predicate(state):
                return state
        raise RuntimeError(message)

    def capture(tag):
        call("capture_screenshot", path=tag + ".png")
        return check_pixels(workspace / (tag + ".png"))

    initial = inspect()
    original = initial["campaign"]
    require(len(original["levels"]) == 3, "模板关卡数量不对")
    time.sleep(0.5)
    before = capture("start")
    if pid:
        # 隔离的 1280×720 默认布局。实际点击 Luma 开关和地图，不依赖测试专用输入入口。
        def click(x, y):
            pointer(pid, "mousemove", "--window", "%1", x, y, "click", 1)
            time.sleep(0.32)

        click(116, 232)
        wait_for(lambda s: s["campaign"]["selected"] == 1, "项目树切换关卡失败")
        click(116, 208)
        wait_for(lambda s: s["campaign"] == original, "无法返回第一关")
        click(900, 109)
        require(changed(before, capture("grid")) > 40, "网格开关没有改变场景")
        require(inspect()["campaign"] == original, "工具栏点击穿透")
        click(422, 588)
        # Same integer grid transform as MapRect::fit, in the default viewport.
        vx, vy, vw, vh = 289, 88, 639, 419
        cols, rows, bar = len(original["levels"][0]["tiles"][0]), 12, 42
        tile = min(vw // cols, (vh - bar) // rows)
        x = vx + (vw - tile * cols) // 2 + 4 * tile + tile // 2
        y = vy + bar + (vh - bar - tile * rows) // 2 + 3 * tile + tile // 2
        click(x, y)
        painted = wait_for(lambda s: s["campaign"]["levels"][0]["tiles"][3][4] == "*", "星晶笔刷未命中")
        press(pid, "ctrl+z")
        wait_for(lambda s: s["campaign"] == original, "撤销画笔失败")
        press(pid, "ctrl+y")
        wait_for(lambda s: s["campaign"] == painted["campaign"], "重做画笔失败")
        press(pid, "ctrl+z")
        wait_for(lambda s: s["campaign"] == original, "画笔还原失败")
        click(144, 588)
        pointer(pid, "mousemove", "--window", "%1", x, y, "mousedown", 1, "sleep", "0.12",
                "mousemove", "--window", "%1", x + 5 * tile, y, "sleep", "0.12", "mouseup", 1)
        wait_for(lambda s: s["campaign"]["levels"][0]["tiles"][3][4:10] == "######", "快速划线不连续")
        press(pid, "ctrl+z")
        wait_for(lambda s: s["campaign"] == original, "笔划未合并成一次撤销")
        click(1030, 311)
        wait_for(lambda s: len(s["campaign"]["levels"]) == 4, "新建关卡失败")
        click(1235, 244)
        wait_for(lambda s: len(s["campaign"]["levels"][1]["tiles"][0]) == 28, "改变宽度失败")
        press(pid, "ctrl+z")
        wait_for(lambda s: len(s["campaign"]["levels"][1]["tiles"][0]) == 26, "撤销宽度失败")
        press(pid, "ctrl+z")
        wait_for(lambda s: s["campaign"] == original, "撤销新关卡失败")
        click(640, 23)
        wait_for(lambda s: s["playing"], "未进入试玩")
        pointer(pid, "keydown", "d", "keydown", "space", "sleep", "0.45", "keyup", "space", "keyup", "d")
        require(changed(before, capture("play")) > 100, "试玩画面未更新")
        press(pid, "Escape")
        wait_for(lambda s: not s["playing"] and s["campaign"] == original, "退出试玩未还原关卡")

    rev = inspect()["revision"]
    edit = dict(expected_revision=rev, level=1, edits=[dict(x=2, y=1, tile="=")])
    bad = dict(edit, edits=edit["edits"] + [dict(x=1, y=10, tile="#")])
    call("pixel_edit", expect_error=True, **bad)
    require(call("pixel_edit", dry_run=True, **edit)["changed"], "试写无变化")
    require(inspect()["campaign"] == original, "试写或无效批次写入了场景")
    new = call("pixel_edit", **edit)
    call("pixel_edit", expect_error=True, **edit)
    edited = inspect()["campaign"]
    require(edited["levels"][0]["tiles"][1][2] == "=", "实际提交未生效")
    if pid:
        press(pid, "ctrl+z")
        wait_for(lambda s: s["campaign"] == original, "AI 编辑无法撤销")
        press(pid, "ctrl+y")
        new = wait_for(lambda s: s["campaign"] == edited, "AI 编辑无法重做")
    moves = json.loads(INPUTS.read_text(encoding="utf-8"))
    result = call("pixel_replay", level=1, moves=moves, expected_revision=new["revision"])
    require(result["won"] and result["ticks"] == 800 and result["deaths"] == 0, "AI 未完成全部关卡")
    require(inspect()["campaign"] == edited, "AI 回放污染场景")
    call("project_save")
    call("project_open", name=name, discard_changes=True)
    require(inspect()["campaign"] == edited, "关卡保存与重开结果不一致")
    capture("reopened")
    call("project_build")
    for _ in range(120):
        status = call("project_build_status")
        if status["status"] not in ("queued", "building"):
            break
        time.sleep(0.25)
    require(status["status"] == "succeeded", f"导出失败 {status}")
    product = workspace / name / "exports" / name / ("windows" if WINDOWS else "linux")
    manifest = json.loads((product / "manifest.json").read_text(encoding="utf-8"))
    packed = product / "assets" / manifest["start_scene"]
    require(json.loads(packed.read_text(encoding="utf-8"))["pixel"] == edited, "导出场景未包含最终关卡")
    require((product / "runtime/fonts/HarmonyOS_Sans_SC.ttf").is_file(), "随包字体缺失")
    return product, {"ai": result}


def replay(product, out, env):
    game = product / ("star-lantern" + EXT)
    capture, logs = out / "captures", out / "logs"
    with (out / "player.log").open("w") as log:
        subprocess.run([game, "--run", "--host", "window", "--player-root", product, "--log-dir", logs],
                       env=dict(env, HEZHOU_PIXEL_CAPTURE_DIR=str(capture), HEZHOU_PLAYER_WINDOW_FRAMES="800",
                                HEZHOU_PIXEL_REPLAY=str(INPUTS)), cwd=out,
                       stdout=log, stderr=subprocess.STDOUT, timeout=240, check=True)
    frames = [json.loads(line.split("pixel ", 1)[1]) for line in
              (logs / "player.log").read_text(encoding="utf-8").splitlines() if "pixel {" in line]
    require({f["level"] for f in frames} == {1, 2, 3}, "关卡切换记录不完整")
    final = frames[-1]
    require(final["frame"] == 800 and final["won"] and final["deaths"] == 0, "独立游戏通关失败")
    # 独立游戏占满窗口。排除 HUD，保留角色可能出现的两侧及地面。
    images = [b"".join(sample_frame(capture / f"pixel-{i:04}.png")[12:]) for i in (1, 400, 700, 800)]
    require(all(changed(a, b) > 100 for a, b in zip(images, images[1:])), "独立游戏画面未变化")
    return final["frame"]


if __name__ == "__main__":
    main(author, replay, "LanternLab", "pixel-", __doc__)
