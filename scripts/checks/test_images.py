"""Independent scanline fixtures for the packaged capture reader."""
import struct
import tempfile
import unittest
import zlib
from pathlib import Path
from unittest.mock import patch
from images import pixel_changes, pixel_mask, png_rgb
from replays import Failure, check_background_frames


def write_png(path, rows, colour=2, width=2):
    def chunk(kind, body):
        return struct.pack(">I", len(body)) + kind + body + struct.pack(">I", zlib.crc32(kind + body))
    header = struct.pack(">IIBBBBB", width, len(rows), 8, colour, 0, 0, 0)
    path.write_bytes(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header)
                     + chunk(b"IDAT", zlib.compress(b"".join(rows))) + chunk(b"IEND", b""))


class CaptureImages(unittest.TestCase):
    def test_all_five_scanline_filters(self):
        encoded = (
            ([10, 20, 30, 40, 50, 60], [15, 30, 45, 90, 100, 110]),
            ([10, 20, 30, 30, 30, 30], [15, 30, 45, 75, 70, 65]),
            ([10, 20, 30, 40, 50, 60], [5, 10, 15, 50, 50, 50]),
            ([10, 20, 30, 35, 40, 45], [10, 20, 30, 63, 60, 58]),
            ([10, 20, 30, 30, 30, 30], [5, 10, 15, 50, 50, 50]),
        )
        expected = bytes([10, 20, 30, 40, 50, 60, 15, 30, 45, 90, 100, 110])
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "filter.png"
            for method, rows in enumerate(encoded):
                with self.subTest(method=method):
                    write_png(path, [bytes([method, *row]) for row in rows])
                    self.assertEqual(png_rgb(path), (2, 2, expected))

    def test_rgba_captures_ignore_alpha_in_colour_comparisons(self):
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "rgba.png"
            write_png(path, [bytes([0, 1, 2, 3, 0, 4, 5, 6, 255])] * 2, colour=6)
            self.assertEqual(png_rgb(path)[2], bytes([1, 2, 3, 4, 5, 6] * 2))

    def test_pixel_change_direction_and_threshold(self):
        with tempfile.TemporaryDirectory() as folder:
            a, b = Path(folder) / "a.png", Path(folder) / "b.png"
            write_png(a, [bytes([0, 0, 10, 200]), bytes([0, 10, 10, 10])], width=1)
            write_png(b, [bytes([0, 0, 40, 100]), bytes([0, 11, 10, 9])], width=1)
            self.assertEqual(pixel_changes(a, b, region=(0, 1, 1, 2)),
                             {"changed": 0, "darker": 0, "brighter": 0, "maximum": 1, "bounds": []})
            with self.assertRaises(ValueError):
                pixel_changes(a, b, region=(0, 0, 2, 2))
            self.assertEqual(pixel_changes(a, b), {"changed": 1, "darker": 1, "brighter": 1, "maximum": 100, "bounds": [0, 0, 0, 0]})
            # Black on the first frame and visible on the next is a real change.
            write_png(a, [bytes([0, 0, 0, 0]), bytes([0, 10, 10, 10])], width=1)
            self.assertEqual(pixel_changes(a, b)["changed"], 1)

    def test_background_requires_both_bands_and_a_stable_view(self):
        with tempfile.TemporaryDirectory() as folder, patch("builtins.print"):
            first, last = Path(folder) / "first.png", Path(folder) / "last.png"
            black = bytes(1 + 1024 * 3)
            street = bytes([0]) + bytes([70, 75, 80]) * 1024
            sky = bytes([0]) + bytes([150, 160, 170]) * 1024
            visible = [sky] * 640 + [street] * 128
            write_png(last, visible, width=1024)
            # One changed row in the comparison band is harmless.
            write_png(first, visible[:-1] + [black], width=1024)
            check_background_frames(first, last)
            for label, rows in (("blank", [black] * 768), ("no skyline", [black] * 640 + visible[640:]),
                                ("no street", visible[:640] + [black] * 128)):
                write_png(first, rows, width=1024)
                for a, b in ((first, first), (first, last), (last, first)):
                    with self.subTest(label=label, a=a, b=b), self.assertRaises(Failure):
                        check_background_frames(a, b)
            write_png(first, visible[:-16] + [sky] * 16, width=1024)
            with self.assertRaisesRegex(Failure, "spawn-view"):
                check_background_frames(first, last)

    def test_identical_rows_change_nothing(self):
        with tempfile.TemporaryDirectory() as folder:
            a, b = Path(folder) / "a.png", Path(folder) / "b.png"
            write_png(a, [bytes([0, 5, 5, 5, 9, 9, 9]), bytes([0, 1, 2, 3, 4, 5, 6])])
            write_png(b, [bytes([0, 5, 5, 5, 9, 9, 9]), bytes([0, 1, 2, 3, 4, 5, 60])])
            self.assertEqual(pixel_changes(a, b, region=(0, 0, 2, 1))["maximum"], 0)
            self.assertEqual(pixel_changes(a, b), {"changed": 1, "darker": 0, "brighter": 1, "maximum": 54, "bounds": [1, 1, 1, 1]})

    def test_pixel_mask_marks_pixels_in_every_range(self):
        rgb = bytes([255, 0, 255, 255, 255, 255, 241, 14, 250, 240, 0, 255])
        self.assertEqual(pixel_mask(rgb, range(241, 256), range(0, 15), range(241, 256)), bytes([1, 0, 1, 0]))


if __name__ == "__main__":
    unittest.main()
