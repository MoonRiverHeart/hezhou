#!/usr/bin/env python3
"""核对运行器生成的报告、独立用例清单与落盘产物。"""

from __future__ import annotations

import json
from pathlib import Path
import sys

from check_visual import EXPECTED as SCREENSHOTS, png_size


# 独立于 C# 的注册表，避免注册遗漏后用缩短的实际结果充当预期值。
INTENT_CASES = (
    "intent.new_scene_defaults",
    "intent.create_select_delete_entity",
    "intent.parent_child_hierarchy",
    "intent.undo_redo_property",
    "intent.multi_select_batch",
    "intent.bind_rotation_script",
    "intent.icon_system",
    "intent.shift_range_select",
    "intent.command_palette",
    "intent.console_source_location",
    "intent.hierarchy_drag",
    "intent.material_browser",
    "intent.gizmo_translate",
    "intent.material_assign",
    "intent.gizmo_scale",
    "intent.tab_reorder",
    "intent.dock_collapse",
    "intent.floating_panel",
    "intent.floating_move",
    "intent.texture_browser",
    "intent.texture_dock",
    "intent.texture_bmp",
    "intent.texture_drag_dock",
    "intent.texture_png",
    "intent.asset_grid",
    "intent.console_open_close",
    "intent.running_paused_editing",
    "intent.tree_view",
    "intent.dock_transfer",
    "intent.inspector_row",
    "intent.pbr_scene",
    "intent.viewport_pick",
    "intent.material_color",
)
MODES = {"intent": "Intent Test", "visual": "Visual Check"}
PLANS = {
    MODES["intent"]: ("Intent", INTENT_CASES),
    MODES["visual"]: ("Visual", tuple(Path(name).stem for name in SCREENSHOTS)),
}
TRAVERSAL = ("Sequential Traversal", "Random Traversal", "Stress Test")


def validate_steps(report: dict) -> None:
    mode = report.get("mode")
    if not isinstance(mode, str) or mode not in (*PLANS, *TRAVERSAL):
        raise ValueError(f"未知测试模式 {mode}")
    steps = report.get("steps")
    if not isinstance(steps, list) or not steps:
        raise ValueError("缺少用例明细")
    for key, count in (("steps_total", len(steps)), ("steps_passed", len(steps)), ("steps_failed", 0)):
        if type(report.get(key)) is not int or report[key] != count:
            raise ValueError(f"{key} 应为 {count}，报告为 {report.get(key)}")
    if mode in PLANS:
        kind, expected = PLANS[mode]
        if len(steps) != len(expected):
            raise ValueError(f"{mode} 应有 {len(expected)} 个用例，实际 {len(steps)} 个")
    for i, step in enumerate(steps, 1):
        if (not isinstance(step, dict) or type(step.get("n")) is not int
                or step["n"] != i or step.get("success") is not True):
            raise ValueError(f"第 {i} 步明细缺失、失败或序号错误")
        # 随机、压力和顺序遍历可能多次操作同一个控件。
        if mode in PLANS:
            name = expected[i - 1]
            if step.get("type") != kind or step.get("path") != name:
                raise ValueError(f"第 {i} 步应为 {kind} {name}，实际 {step.get('path')}")
            if kind == "Visual":
                shot = str(step.get("screenshot", "")).replace("\\", "/")
                if Path(shot).parts[-2:] != ("visual", SCREENSHOTS[i - 1]):
                    raise ValueError(f"第 {i} 步截图与用例 {name} 不匹配")


def read_report(root: Path, expected_mode: str | None = None) -> dict:
    if (root / "DONE").read_text(encoding="utf-8-sig").strip() != "pass":
        raise ValueError("编辑器未确认测试完成")
    report = json.loads((root / "report.json").read_text(encoding="utf-8-sig"))
    if not isinstance(report, dict) or report.get("schema") != "hezhou.autotest.v1":
        raise ValueError("schema 不是 hezhou.autotest.v1")
    if expected_mode and report.get("mode") != expected_mode:
        raise ValueError(f"执行了错误的测试模式 {report.get('mode')}")
    validate_steps(report)
    telemetry = report.get("telemetry")
    if not isinstance(telemetry, dict) or any(
        type(telemetry.get(key)) is not int or telemetry[key] != 0 for key in ("errors", "fatal")
    ):
        raise ValueError(f"错误遥测缺失或非零 {telemetry}")
    metrics = report.get("metrics")
    if not isinstance(metrics, dict):
        raise ValueError("缺少测试指标")
    frames = metrics.get("frames")
    if type(frames) is not int or frames < (0 if report["mode"] == MODES["intent"] else 1):
        raise ValueError(f"帧数无效 {frames}")
    gap = metrics.get("max_frame_gap_ms")
    if type(gap) not in (int, float) or not 0 <= gap <= 3000:
        raise ValueError(f"帧间隔无效或发生超过 3 秒卡顿 {gap}")
    summary = (root / "summary.txt").read_text(encoding="utf-8-sig").splitlines()
    total = len(report["steps"])
    for line in ("HZ_AUTOTEST PASS", f"mode={report['mode']}",
                 f"steps={total} passed={total} failed=0", f"frames={frames}"):
        if line not in summary:
            raise ValueError(f"summary.txt 与报告不一致，缺少 {line}")
    if not (root / "ui_tree.txt").read_text(encoding="utf-8-sig").strip():
        raise ValueError("缺少控件树内容")
    png_size(root / "final.png")
    return report


def main(report_dir: str) -> int:
    try:
        result = read_report(Path(report_dir))
    except (ValueError, OSError) as error:
        print(f"AUTOTEST REPORT FAILED: {error}")
        return 1
    print(f"report: mode={result['mode']} steps={result['steps_total']} "
          f"passed={result['steps_passed']} failed={result['steps_failed']} "
          f"frames={result['metrics']['frames']} avg_frame_ms={result['metrics'].get('avg_frame_ms')}")
    print("AUTOTEST REPORT OK")
    return 0


if __name__ == "__main__":
    if len(sys.argv) != 2:
        print("usage: check_autotest_report.py <report_dir>")
        sys.exit(2)
    sys.exit(main(sys.argv[1]))
