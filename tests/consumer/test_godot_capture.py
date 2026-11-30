"""Check Windows desktop isolation without opening a window."""

import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

from godot_capture import run_on_windows_desktop


def thread_desktop_name():
    import win32api
    import win32con
    import win32service

    desktop = win32service.GetThreadDesktop(win32api.GetCurrentThreadId())
    return win32service.GetUserObjectInformation(desktop, win32con.UOI_NAME)


class CaptureTests(unittest.TestCase):
    @unittest.skipUnless(os.name == "nt", "Win32 desktop handles")
    def test_packer_and_its_child_share_a_private_desktop(self):
        with tempfile.TemporaryDirectory() as directory:
            output = Path(directory) / "desktop"
            command = [sys.executable, __file__, "--probe-desktop", output]
            run_on_windows_desktop(command, directory, timeout=15, inherit_desktop=True)
            parent = output.read_text()
            self.assertNotEqual(parent, thread_desktop_name())
            self.assertEqual(parent, output.with_suffix(".child").read_text())


if __name__ == "__main__":
    if sys.argv[1:2] == ["--probe-desktop"]:
        output = Path(sys.argv[2])
        output.write_text(thread_desktop_name())
        if output.suffix != ".child":
            # Mirror the one-file packer's child, which inherits handles without specifying a desktop name.
            subprocess.run([sys.executable, __file__, "--probe-desktop", output.with_suffix(".child")],
                           close_fds=False, creationflags=subprocess.CREATE_NO_WINDOW, check=True)
    else:
        unittest.main()
