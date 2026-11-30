"""Check Windows desktop isolation without opening a window."""

import os
from pathlib import Path
import subprocess
import sys
import tempfile
import threading
import unittest
from unittest.mock import ANY, patch

from godot_capture import run_on_windows_desktop


def thread_desktop_name():
    import win32api
    import win32con
    import win32service

    desktop = win32service.GetThreadDesktop(win32api.GetCurrentThreadId())
    return win32service.GetUserObjectInformation(desktop, win32con.UOI_NAME)


@unittest.skipUnless(os.name == "nt", "Win32 desktop handles")
class CaptureTests(unittest.TestCase):
    def test_packer_and_its_child_share_a_private_desktop(self):
        with tempfile.TemporaryDirectory() as directory:
            output = Path(directory) / "desktop"
            command = [sys.executable, __file__, "--probe-desktop", output]
            run_on_windows_desktop(command, directory, timeout=15, inherit_desktop=True)
            parent = output.read_text()
            self.assertNotEqual(parent, thread_desktop_name())
            self.assertEqual(parent, output.with_suffix(".child").read_text())

    def test_blocked_interaction_times_out_and_terminates_process(self):
        import win32event

        release = threading.Event()
        finished = threading.Event()
        target = None

        def interact(_desktop, _pid, process):
            nonlocal target
            target = process
            release.wait(3)
            finished.set()

        command = [sys.executable, "-c", "import time; time.sleep(10)"]
        try:
            with self.assertRaises(subprocess.TimeoutExpired) as caught:
                run_on_windows_desktop(command, Path.cwd(), timeout=.5, interact=interact)
            self.assertEqual(caught.exception.cmd, command)
            self.assertEqual(caught.exception.timeout, .5)
            self.assertFalse(finished.is_set(), "the runner waited for the blocked callback")
            self.assertIsNotNone(target)
            self.assertEqual(win32event.WaitForSingleObject(target, 1000), win32event.WAIT_OBJECT_0)
        finally:
            release.set()

    def test_stalled_interaction_after_process_exit_does_not_hold_interpreter_open(self):
        subprocess.run([sys.executable, __file__, "--probe-stalled-interaction"], check=True, timeout=10,
                       creationflags=subprocess.CREATE_NO_WINDOW)

    def test_immediate_callback_error_is_preserved(self):
        error = TimeoutError("window did not become ready")

        def interact(*_):
            raise error

        with self.assertRaises(TimeoutError) as caught:
            run_on_windows_desktop([sys.executable, "-c", "pass"], Path.cwd(), timeout=5, interact=interact)
        self.assertIs(caught.exception, error)

    def test_process_wait_uses_only_the_time_left_by_interaction(self):
        import win32event

        with patch("godot_capture.monotonic", return_value=100) as clock:
            def interact(*_):
                clock.return_value += 3

            with patch.object(win32event, "WaitForSingleObject", wraps=win32event.WaitForSingleObject) as wait:
                run_on_windows_desktop([sys.executable, "-c", "pass"], Path.cwd(), timeout=5, interact=interact)
        wait.assert_called_once_with(ANY, 2000)


def probe_stalled_interaction():
    import win32event

    exited = threading.Event()

    def stall(_desktop, _pid, process):
        if win32event.WaitForSingleObject(process, 2000) == win32event.WAIT_OBJECT_0:
            exited.set()
        threading.Event().wait(15)  # Longer than the enclosing interpreter test.

    command = [sys.executable, "-c", "pass"]
    try:
        run_on_windows_desktop(command, Path.cwd(), timeout=2, interact=stall)
    except subprocess.TimeoutExpired:
        assert exited.is_set(), "the target should already have exited"
    else:
        raise AssertionError("a stalled interaction was reported as successful")


if __name__ == "__main__":
    if sys.argv[1:2] == ["--probe-desktop"]:
        output = Path(sys.argv[2])
        output.write_text(thread_desktop_name())
        if output.suffix != ".child":
            # Mirror the one-file packer's child, which inherits handles without specifying a desktop name.
            subprocess.run([sys.executable, __file__, "--probe-desktop", output.with_suffix(".child")],
                           close_fds=False, creationflags=subprocess.CREATE_NO_WINDOW, check=True)
    elif sys.argv[1:2] == ["--probe-stalled-interaction"]:
        probe_stalled_interaction()
    else:
        unittest.main()
