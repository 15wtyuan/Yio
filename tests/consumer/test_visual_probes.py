import tempfile
import unittest
from pathlib import Path
from unittest.mock import Mock, call

from PIL import Image
from museum_cases import _browser_steps
from museum_type import verify_ink


class VisualProbeTests(unittest.TestCase):
    def test_failed_read_restores_and_detaches_both_sessions(self):
        page, timeline, touch = Mock(), Mock(), Mock()
        page.context.new_cdp_session.side_effect = [timeline, touch]
        page.locator.return_value.bounding_box.return_value = {"x": 0, "y": 0}
        page.locator.return_value.wait_for.side_effect = TimeoutError("missing probe")
        steps = [{"touch": ["start", "target", 5, 5], "checks": [{"id": "missing"}]}]
        with self.assertRaisesRegex(TimeoutError, "missing probe"):
            _browser_steps(page, "A03", steps, [], None, True)
        self.assertEqual(timeline.method_calls, [
            call.send("Animation.enable"), call.send("Animation.setPlaybackRate", {"playbackRate": 1}),
            call.send("Animation.setPlaybackRate", {"playbackRate": 0}),
            call.send("Animation.setPlaybackRate", {"playbackRate": 1}), call.detach(),
        ])
        self.assertEqual(touch.method_calls[-2:], [
            call.send("Emulation.setTouchEmulationEnabled", {"enabled": False}), call.detach(),
        ])

    def test_line_count_at_rounded_crop_edges(self):
        lines = [True, False, True]
        probe = {"id": "hard", "ink": {"line_height": 24, "lines": lines}}
        cases = {"T02": [{"checks": [probe]}]}
        with tempfile.TemporaryDirectory() as tmp:
            frames = Path(tmp)
            for height in (71, 72, 73, 96):
                with self.subTest(height=height):
                    image = Image.new("L", (12, height), 255)
                    for y in (8, 56):
                        image.putpixel((5, y), 0)
                    image.save(frames / "T02-0.png")
                    reading = {"inkRect": [0, 0, 12, height]}
                    args = frames, "T02", 0, probe, reading, {"T02": [[reading]]}, cases
                    if height == 96:
                        with self.assertRaisesRegex(AssertionError, "line box"):
                            verify_ink(*args)
                    else:
                        verify_ink(*args)
                        self.assertEqual(reading["inkLines"], lines)


if __name__ == "__main__":
    unittest.main()
