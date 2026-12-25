#!/usr/bin/env python3
"""验证编辑器截图、关键控件操作与渲染结果。只需标准库，安装 Pillow 后加速读图。"""

from __future__ import annotations

from io import BytesIO
import pathlib
import struct
import sys
import zlib

try:
    from PIL import Image
except ImportError:
    Image = None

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
    return _dimensions(path.read_bytes())


def _dimensions(data: bytes) -> tuple[int, int]:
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
            if 0 in dimensions:
                raise ValueError("PNG 尺寸为零")
        if tag == b"IDAT" and length:
            pixels = True
        if tag == b"IEND" and length == 0 and pixels and dimensions:
            if end + 4 != len(data):
                raise ValueError("PNG 结束标记后有多余数据")
            return dimensions
        offset = end + 4
    raise ValueError("PNG 缺少图像或结束标记")


def _rows(data: bytes, channels: int):
    """未安装 Pillow 时按 PNG 的五种行过滤器还原非交错 RGB(A)8。"""
    stride = 1280 * channels
    if Image is not None:
        with Image.open(BytesIO(data)) as image:
            pixels = image.tobytes()
        if len(pixels) != stride * 720:
            raise ValueError("PNG 像素尺寸不符")
        for row in range(0, len(pixels), stride):
            yield pixels[row:row + stride]
        return
    offset = 8
    stream = bytearray()
    while offset < len(data):
        length, tag = struct.unpack_from(">I4s", data, offset)
        if tag == b"IDAT":
            stream.extend(data[offset + 8:offset + 8 + length])
        offset += length + 12
    expected = (stride + 1) * 720
    decoder = zlib.decompressobj()
    pixels = decoder.decompress(stream, expected + 1)
    if not decoder.eof or len(pixels) != expected:
        raise ValueError("PNG 像素尺寸不符")

    previous = bytearray(stride)
    for y in range(720):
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
        yield current
        previous = current


def sample_frame(path: pathlib.Path) -> tuple[bytes, ...]:
    """每四个像素采一个 RGB 值，忽略 PNG 编码、元数据和 alpha 通道。"""
    data = path.read_bytes()
    width, height = _dimensions(data)
    if (width, height) != (1280, 720):
        raise ValueError(f"截图尺寸异常 {width}x{height}")
    if data[24:29] not in (bytes((8, 2, 0, 0, 0)), bytes((8, 6, 0, 0, 0))):
        raise ValueError("截图必须是非交错 RGB8 或 RGBA8")
    channels = 4 if data[25] == 6 else 3
    frame = []
    for y, row in enumerate(_rows(data, channels)):
        if y % 4 == 0:
            sampled = bytearray(320 * 3)
            for c in range(3):
                sampled[c::3] = row[c::channels * 4]
            frame.append(bytes(sampled))
    return tuple(frame)


# 关闭弹窗、恢复停靠、使用另一种拖放操作时，允许回到同一状态。
RESTORED = ({7, 10, 12}, {13, 15}, {22, 24, 27}, {29, 32}, {30, 31, 33})

# 前、后、受影响区域（左、上、右、下）、最少变化采样点数。
# 搜索与打开控制台前的初始布局比较，避免关闭控制台本身掩盖无效搜索。
PANEL_CHANGES = (
    (1, 3, (0, 556, 932, 684), 100),       # 资产搜索
    (1, 4, (0, 76, 276, 420), 100),        # 项目搜索
    (4, 5, (940, 72, 1280, 608), 100),     # 多选检查器
    (12, 13, (0, 56, 276, 420), 100),      # Shift 范围选择
    (15, 16, (940, 72, 1280, 608), 100),   # 属性行
    (16, 17, (0, 56, 276, 420), 100),      # 层级拖动
    (21, 22, (0, 524, 940, 552), 16),      # 重排标签
)


def verify_panel_pixels(frames: list[tuple[bytes, ...]]) -> list[str]:
    errors = []
    seen = {}
    for index, frame in enumerate(frames, 1):
        # 顶部帧计数和底部状态栏变化不能代替控件内容变化。
        first = seen.setdefault(frame[13:169], index)
        if first != index and not any(first in group and index in group for group in RESTORED):
            errors.append(f"画面重复 {EXPECTED[first - 1]} / {EXPECTED[index - 1]}")
    for before, after, (x0, y0, x1, y1), minimum in PANEL_CHANGES:
        changed = 0
        for y in range(y0 // 4, y1 // 4):
            left, right = frames[before - 1][y], frames[after - 1][y]
            for x in range(x0 // 4 * 3, x1 // 4 * 3, 3):
                if any(abs(left[c] - right[c]) > 16 for c in range(x, x + 3)):
                    changed += 1
            if changed >= minimum:
                break
        if changed < minimum:
            errors.append(f"{EXPECTED[after - 1]} 面板内容变化不足，采样点 {changed}/{minimum}")
    return errors


def verify_scene_pixels(samples: list[tuple[bytes, ...]]) -> list[str]:
    frames = [{(x, y): image[y // 4][x // 4 * 3:x // 4 * 3 + 3]
               for y in range(92, 504, 4) for x in range(296, 924, 4)} for image in samples[33:38]]
    scene, letterbox, material, grid_off, normals = frames
    issues = []
    # 统计整块区域，允许不同 GPU 的抗锯齿和色调映射存在细微差异。
    def count(frame, matches):
        return sum(matches(*rgb) for (x, y), rgb in frame.items()
                   if 540 < x < 740 and 210 < y < 390)

    if count(scene, lambda r, g, b: b > r + 50 and b > g + 20) < 300:
        issues.append("默认 PBR 场景未出现蓝色主体")
    # 1280 × 720 默认视口为 639 × 419。切换 4:3 后两边应露出视口背景。
    # 从视口外沿取色，排除仅改变投影或网格、没有留白的情况。
    margin = samples[34][56][210:213]  # (280, 224)
    for edge in (296, 900):
        if sum(rgb == margin and scene[x, y] != margin for (x, y), rgb in letterbox.items()
               if edge <= x < edge + 24) < 500:
            issues.append("切换 4:3 后缺少画幅留白")
            break
    # 模型卡片下方应显示浅色名称。状态栏始于 y=690，不能盖住这一行。
    if sum(min(row[x:x + 3]) > 150 for row in samples[33][164:169]
           for x in range(0, 600, 3)) < 8:
        issues.append("模型卡片名称缺失或被状态栏遮挡")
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

    frames = []
    for name in EXPECTED:
        path = base / name
        if not path.is_file():
            errors.append(f"缺少截图: {name}")
            continue
        try:
            frame = sample_frame(path)
        except (ValueError, OSError, zlib.error) as exc:
            errors.append(f"截图格式错误: {name}: {exc}")
            continue
        if len(set(frame[13:169])) < 8:
            errors.append(f"截图疑似空白: {name}")
        frames.append(frame)

    if not errors:
        errors.extend(verify_panel_pixels(frames))
        errors.extend(verify_scene_pixels(frames))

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
