#!/usr/bin/env python3
"""视觉回归基础校验：关键 UI 截图存在、尺寸正确、不是空文件。

完整像素 diff 需要基线图；这里先做 CI 可执行的硬性检查，防止
visual mode 静默失败或截图路径错位。
"""

from __future__ import annotations

import pathlib
import struct
import sys
import zlib

EXPECTED = [
    "01_rotation_script_binding.png",
    "02_console.png",
    "03_asset_search.png",
    "04_project_search.png",
    "05_multi_select.png",
    "06_theme_light.png",
    "07_theme_dark.png",
    "08_widget_gallery_dark.png",
    "09_widget_gallery_light.png",
    "10_editor_restored.png",
    "11_right_panel_max.png",
    "12_dock_restored.png",
    "13_shift_range_select.png",
    "14_command_palette.png",
    "15_palette_closed.png",
    "16_inspector_rows.png",
    "17_hierarchy_drag.png",
    "18_material_tab.png",
    "19_gizmo_translate.png",
    "20_material_assign.png",
    "21_gizmo_scale.png",
    "22_tab_reorder.png",
    "23_asset_collapsed.png",
    "24_dock_restored_2.png",
    "25_floating_panel.png",
    "26_floating_moved.png",
    "27_floating_closed.png",
    "28_texture_tab.png",
    "29_texture_docked_right.png",
    "30_texture_dock_restored.png",
    "31_texture_bmp.png",
    "32_drag_dock_right.png",
    "33_drag_dock_back.png",
    "34_pbr_scene.png",
    "35_viewport_4_3.png",
    "36_material_color.png",
    "37_pbr_no_grid.png",
    "38_world_normals.png",
]


def png_size(path: pathlib.Path) -> tuple[int, int]:
    data = path.read_bytes()
    if data[:8] != b"\x89PNG\r\n\x1a\n":
        raise ValueError("PNG 签名错误")
    offset = 8
    dimensions = None
    pixels = False
    while offset + 12 <= len(data):
        length, tag = struct.unpack_from(">I4s", data, offset)
        end = offset + 8 + length
        if end + 4 > len(data):
            raise ValueError("PNG 数据块不完整")
        crc, = struct.unpack_from(">I", data, end)
        if zlib.crc32(data[offset + 4:end]) != crc:
            raise ValueError("PNG 校验和错误")
        if tag == b"IHDR" and length == 13 and offset == 8:
            dimensions = struct.unpack_from(">II", data, offset + 8)
        if tag == b"IDAT" and length:
            pixels = True
        if tag == b"IEND" and length == 0 and pixels and dimensions:
            return dimensions
        offset = end + 4
    raise ValueError("PNG 缺少图像或结束标记")



def sample_preview(path: pathlib.Path) -> dict[tuple[int, int], tuple[int, ...]]:
    """读取固定 1280×720 编辑器基线中的视口采样点，仅需 Python 标准库。"""
    data = path.read_bytes()
    if data[24:29] not in (bytes((8, 2, 0, 0, 0)), bytes((8, 6, 0, 0, 0))):
        raise ValueError("截图必须是非交错 RGB8 或 RGBA8")
    channels = 4 if data[25] == 6 else 3
    offset = 8
    stream = bytearray()
    while offset < len(data):
        length, tag = struct.unpack_from(">I4s", data, offset)
        if tag == b"IDAT":
            stream.extend(data[offset + 8:offset + 8 + length])
        offset += length + 12
    stride = 1280 * channels
    pixels = zlib.decompress(stream)
    if len(pixels) != (stride + 1) * 720:
        raise ValueError("PNG 像素尺寸不符")

    # 逆滤波到最后一个采样点。采样范围不含状态栏、工具栏、属性面板和帧计数。
    previous = bytearray(900 * channels)
    samples = {}
    for y in range(488):
        row = (stride + 1) * y
        kind = pixels[row]
        current = bytearray(pixels[row + 1:row + 1 + len(previous)])
        if kind > 4:
            raise ValueError("PNG 行过滤器错误")
        if kind:
            for i, v in enumerate(current):
                a = current[i - channels] if i >= channels else 0
                b = previous[i]
                if kind == 4:
                    c = previous[i - channels] if i >= channels else 0
                    pa, pb, pc = abs(b - c), abs(a - c), abs(a + b - c - c)
                    predict = a if pa <= pb and pa <= pc else b if pb <= pc else c
                else:
                    predict = a if kind == 1 else b if kind == 2 else (a + b) // 2
                current[i] = (v + predict) & 255
        if y >= 80 and y % 4 == 0:
            for x in range(396, 896, 4):
                samples[x, y] = tuple(current[x * channels:x * channels + 3])
        previous = current
    return samples


def verify_scene_pixels(base: pathlib.Path) -> list[str]:
    frames = [sample_preview(base / name) for name in EXPECTED[33:38]]
    scene, letterbox, material, grid_off, normals = frames
    issues = []
    # 统计整块区域，允许不同 GPU 的抗锯齿和色调映射存在细微差异。
    def count(frame, matches):
        return sum(matches(*rgb) for (x, y), rgb in frame.items()
                   if 540 < x < 740 and 210 < y < 390)

    if count(scene, lambda r, g, b: b > r + 50 and b > g + 20) < 300:
        issues.append("默认 PBR 场景未出现蓝色主体")
    if sum(scene[p] != letterbox[p] for p in scene if p[1] <= 84) < 100:
        issues.append("切换 4:3 后缺少画幅留白")
    if count(material, lambda r, g, b: r > b + 65 and r > g + 25) < 300:
        issues.append("修改基础色后主体未转为橙色")
    if sum(max(abs(a - b) for a, b in zip(rgb, grid_off[p])) > 8
           for p, rgb in material.items() if p[1] > 390) < 50:
        issues.append("关闭网格后地面图像未变化")
    if count(normals, lambda r, g, b: r < 70 and g > 145 and b > 145) < 100:
        issues.append("世界法线视图缺少立方体负 X 面")
    return issues


def main(root: str) -> int:
    base = pathlib.Path(root) / "visual"
    errors: list[str] = []

    for name in EXPECTED:
        path = base / name
        if not path.exists():
            errors.append(f"缺少截图: {name}")
            continue
        if path.stat().st_size < 20_000:
            errors.append(f"截图疑似空白/过小: {name} ({path.stat().st_size} bytes)")
            continue
        try:
            width, height = png_size(path)
        except ValueError as e:
            errors.append(f"截图格式错误: {name}: {e}")
            continue
        if width != 1280 or height != 720:
            errors.append(f"截图尺寸异常: {name} = {width}x{height}")
        print(f"visual OK: {name} {width}x{height} {path.stat().st_size} bytes")

    # 核对几组操作前后必须产生可见变化的场景，捕捉重复写入同一帧的回归。
    for before, after in [(6, 7), (11, 12), (23, 24), (25, 26), (28, 29), (32, 33)]:
        left, right = (base / EXPECTED[i - 1] for i in (before, after))
        if left.is_file() and right.is_file() and left.read_bytes() == right.read_bytes():
            errors.append(f"操作前后截图相同 {left.name} / {right.name}")

    if not errors:
        try:
            errors.extend(verify_scene_pixels(base))
        except (ValueError, zlib.error) as exc:
            errors.append(f"场景像素校验失败 {exc}")

    if errors:
        print("VISUAL CHECK FAILED")
        for e in errors:
            print(" - " + e)
        return 1

    print("VISUAL CHECK OK")
    return 0


if __name__ == "__main__":
    if len(sys.argv) != 2:
        print("usage: check_visual.py <report_dir>")
        sys.exit(2)
    sys.exit(main(sys.argv[1]))
