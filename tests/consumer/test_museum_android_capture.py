"""Unit tests for raw/PNG screencap decoding and catalog sharding helpers."""

import importlib.util
import io
import struct
import subprocess
import sys
import unittest
from pathlib import Path

from PIL import Image

sys.path.insert(0, str(Path(__file__).resolve().parent))

from museum_android import capture_screencap, decode_screencap, split_screencap_stream  # noqa: E402
from museum_android_layout import parse_slice  # noqa: E402


def raw_screencap_frame(image, header_words=4):
    rgba = image.convert("RGBA").tobytes()
    if header_words == 4:
        header = struct.pack("<IIII", image.width, image.height, 1, 0)
    else:
        header = struct.pack("<III", image.width, image.height, 1)
    return header + rgba


class CaptureTests(unittest.TestCase):
    def test_decode_raw_16_and_12_byte_headers_and_png(self):
        sample = Image.new("RGB", (4, 3), "#39734d")
        sample.putpixel((2, 1), (0xF0, 0xB4, 0x3C))

        for words in (4, 3):
            decoded = decode_screencap(raw_screencap_frame(sample, header_words=words))
            self.assertEqual(decoded.size, sample.size)
            self.assertEqual(decoded.tobytes(), sample.tobytes())

        buf = io.BytesIO()
        sample.save(buf, format="PNG")
        decoded_png = decode_screencap(buf.getvalue())
        self.assertEqual(decoded_png.tobytes(), sample.tobytes())

    def test_split_raw_and_png_streams(self):
        first = Image.new("RGB", (3, 2), "#80b6a0")
        second = Image.new("RGB", (3, 2), "#e3836e")

        raw_stream = raw_screencap_frame(first) + raw_screencap_frame(second)
        frames = split_screencap_stream(raw_stream)
        self.assertEqual(len(frames), 2)
        self.assertEqual(frames[0].tobytes(), first.tobytes())
        self.assertEqual(frames[1].tobytes(), second.tobytes())

        png_stream = bytearray()
        for img in (first, second):
            buf = io.BytesIO()
            img.save(buf, format="PNG")
            png_stream.extend(buf.getvalue())
        png_frames = split_screencap_stream(bytes(png_stream))
        self.assertEqual(len(png_frames), 2)
        self.assertEqual(png_frames[0].tobytes(), first.tobytes())
        self.assertEqual(png_frames[1].tobytes(), second.tobytes())

    def test_rejects_invalid_raw_format(self):
        bad = struct.pack("<IIII", 2, 2, 5, 0) + b"\x00" * 16
        with self.assertRaises(ValueError):
            decode_screencap(bad)

    def test_capture_screencap_retries_short_read_and_falls_back_to_png(self):
        sample = Image.new("RGB", (4, 3), "#39734d")
        full_raw = raw_screencap_frame(sample)
        truncated = full_raw[:-8]
        png_buf = io.BytesIO()
        sample.save(png_buf, format="PNG")
        png_bytes = png_buf.getvalue()

        # Single transient short read retries raw screencap and succeeds without falling back.
        shot_cmd = ["screencap"]
        calls = []
        responses = iter([truncated, full_raw])

        def fetch_once(command, timeout):
            calls.append((command, timeout))
            return next(responses)

        img = capture_screencap(fetch_once, shot_cmd, delay=0)
        self.assertEqual(img.tobytes(), sample.tobytes())
        self.assertEqual(shot_cmd, ["screencap"])
        self.assertEqual([cmd for cmd, _ in calls], [["exec-out", "screencap"], ["exec-out", "screencap"]])

        # Repeated raw short reads fall back to PNG (`screencap -p`).
        shot_cmd = ["screencap"]
        calls = []
        responses = iter([truncated, truncated, png_bytes])

        def fetch_fallback(command, timeout):
            calls.append((command, timeout))
            return next(responses)

        img = capture_screencap(fetch_fallback, shot_cmd, delay=0)
        self.assertEqual(img.tobytes(), sample.tobytes())
        self.assertEqual(shot_cmd, ["screencap -p"])
        self.assertEqual(
            [cmd for cmd, _ in calls],
            [["exec-out", "screencap"], ["exec-out", "screencap"], ["exec-out", "screencap", "-p"]],
        )

    def test_parse_slice_validation(self):
        self.assertEqual(parse_slice("1/4"), (1, 4))
        self.assertEqual(parse_slice("4/4"), (4, 4))
        for bad in ("0/4", "5/4", "abc", "1"):
            with self.assertRaises(ValueError):
                parse_slice(bad)

    def test_verify_handset_resolves_repo_root_and_help(self):
        repo_root = Path(__file__).resolve().parents[2]
        script = repo_root / "tools/verify-handset.py"
        spec = importlib.util.spec_from_file_location("yio_verify_handset", script)
        module = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(module)
        self.assertEqual(module.ROOT, repo_root)
        self.assertTrue((module.ROOT / "tests/consumer/museum_android.py").is_file())
        self.assertTrue((module.ROOT / "examples/native-museum/project.godot").is_file())
        help_run = subprocess.run([sys.executable, str(script), "--help"], capture_output=True, text=True)
        self.assertEqual(help_run.returncode, 0, help_run.stderr)
        self.assertIn("--serial", help_run.stdout)


if __name__ == "__main__":
    unittest.main()
