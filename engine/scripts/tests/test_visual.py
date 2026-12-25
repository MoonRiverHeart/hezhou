from pathlib import Path
import struct
import sys
import tempfile
import unittest
from unittest.mock import patch
import zlib

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import check_visual as visual


def screenshot(level):
    def chunk(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))

    header = struct.pack(">IIBBBBB", 1280, 720, 8, 2, 0, 0, 0)
    rows = b"".join(b"\0" + bytes((y % 256, 172, 42)) * 1280 for y in range(720))
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header)
            + chunk(b"IDAT", zlib.compress(rows, level)) + chunk(b"IEND", b""))


class VisualTests(unittest.TestCase):
    def setUp(self):
        # 每帧一组不同的条纹，避免在测试仓库里保存二进制截图。
        self.frames = [tuple(bytes((i * 47 % 256, y, 42)) * 320 for y in range(180))
                       for i in range(len(visual.EXPECTED))]

    def test_distinct_png_encodings_have_the_same_pixels(self):
        with tempfile.TemporaryDirectory() as directory:
            first, second = Path(directory) / "one.png", Path(directory) / "two.png"
            first.write_bytes(screenshot(1))
            second.write_bytes(screenshot(9))
            self.assertNotEqual(first.read_bytes(), second.read_bytes())
            samples = visual.sample_frame(first)
            self.assertEqual(samples[1][:3], bytes((4, 172, 42)))
            with patch.object(visual, "Image", None):
                self.assertEqual(samples, visual.sample_frame(second))
            second.write_bytes(second.read_bytes()[:-12])
            with self.assertRaises(ValueError):
                visual.sample_frame(second)

    def test_restoring_an_earlier_panel_layout_is_valid(self):
        for group in visual.RESTORED:
            for index in group:
                self.frames[index - 1] = self.frames[min(group) - 1]
        self.assertEqual(visual.verify_panel_pixels(self.frames), [])

    def test_console_cannot_replace_any_of_the_seven_panel_actions(self):
        console = self.frames[1]
        replaced = (3, 4, 5, 13, 16, 17, 22)
        for index in replaced:
            original = self.frames[index - 1]
            # 即使帧号或状态栏更新，仍应认出相同的控制台画面。
            self.frames[index - 1] = original[:13] + console[13:169] + original[169:]
        errors = visual.verify_panel_pixels(self.frames)
        for index in replaced:
            self.assertTrue(any(visual.EXPECTED[index - 1] in e and "重复" in e for e in errors))

    def test_four_three_requires_both_side_margins_and_visible_asset_names(self):
        def frame(right):
            row = b"\x18" * 3 * 83 + b"\x80" * 3 * 139 + bytes([right]) * 3 * 98
            return (row,) * 180

        self.frames[33] = tuple(b"\x80" * 960 for _ in range(180))
        self.frames[34] = frame(128)
        errors = visual.verify_scene_pixels(self.frames)
        self.assertTrue(any("留白" in e for e in errors))
        self.assertTrue(any("卡片名称" in e for e in errors))
        self.frames[33] = self.frames[33][:166] + (b"\xff" * 960,) + self.frames[33][167:]
        self.frames[34] = frame(24)
        errors = visual.verify_scene_pixels(self.frames)
        self.assertFalse(any("留白" in e or "卡片名称" in e for e in errors))

    def test_unrelated_changes_do_not_mask_a_stuck_tab_bar(self):
        self.frames[21] = self.frames[21][:90] + self.frames[20][90:]
        errors = visual.verify_panel_pixels(self.frames)
        self.assertTrue(any("22_tab_reorder" in error and "变化不足" in error for error in errors))


if __name__ == "__main__":
    unittest.main()
