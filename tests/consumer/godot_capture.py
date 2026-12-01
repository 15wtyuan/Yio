"""Run graphical acceptance probes on a private Windows desktop or the current Linux display."""

from concurrent.futures import Future, wait
from contextlib import ExitStack
from math import ceil
import os
from pathlib import Path
import subprocess
import sys
import tempfile
from threading import Thread
from time import monotonic
import uuid


def _start_interaction(interact, desktop_name, pid, process):
    import win32api
    import win32con
    import win32service

    # A blocked callback can outlive the caller's handles after the job is terminated.
    current = win32api.GetCurrentProcess()
    worker_process = win32api.DuplicateHandle(current, process, current, 0, False, win32con.DUPLICATE_SAME_ACCESS)
    outcome = Future()

    def drive_window():
        try:
            with ExitStack() as cleanup:
                cleanup.callback(worker_process.Close)
                original = win32service.GetThreadDesktop(win32api.GetCurrentThreadId())
                desktop = win32service.OpenDesktop(desktop_name, 0, False, win32con.GENERIC_ALL)
                cleanup.callback(desktop.CloseDesktop)
                desktop.SetThreadDesktop()
                cleanup.callback(original.SetThreadDesktop)
                interact(desktop, pid, worker_process)
        except BaseException as exc:
            outcome.set_exception(exc)
        else:
            outcome.set_result(None)

    # An unresponsive UI driver must not be joined at interpreter shutdown.
    Thread(target=drive_window, daemon=True).start()
    return outcome


def run_on_windows_desktop(command, cwd, timeout=240, *, interact=None, env=None, inherit_desktop=False):
    """Wait for both the command and its optional UI callback under one deadline."""
    import win32api
    import win32con
    import win32event
    import win32job
    import win32process
    import win32service

    deadline = monotonic() + timeout
    name = "Yio-test-" + uuid.uuid4().hex
    with ExitStack() as cleanup:
        desktop = win32service.CreateDesktop(name, 0, win32con.GENERIC_ALL, None)
        cleanup.callback(desktop.CloseDesktop)
        job = win32job.CreateJobObject(None, name)
        cleanup.callback(job.Close)
        info_class = win32job.JobObjectExtendedLimitInformation
        limits = win32job.QueryInformationJobObject(job, info_class)
        limits["BasicLimitInformation"]["LimitFlags"] |= win32job.JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE
        win32job.SetInformationJobObject(job, info_class, limits)
        startup = win32process.STARTUPINFO()
        startup.lpDesktop = name
        process, thread, pid, _ = win32process.CreateProcess(
            str(command[0]), subprocess.list2cmdline(list(map(str, command))),
            None, None, False, win32con.CREATE_NO_WINDOW | win32con.CREATE_SUSPENDED,
            env, str(cwd), startup,
        )
        cleanup.callback(process.Close)
        cleanup.callback(thread.Close)
        try:
            win32job.AssignProcessToJobObject(job, process)
            if inherit_desktop:
                # PyInstaller's Tk child inherits handles. Give only this packer its desktop to pass on.
                remote_handle = win32api.DuplicateHandle(win32api.GetCurrentProcess(), int(desktop), process,
                                                         0, True, win32con.DUPLICATE_SAME_ACCESS)
                remote_handle.Detach()  # The handle belongs to the packer and closes with it.
        except BaseException:
            win32process.TerminateProcess(process, 1)
            raise
        win32process.ResumeThread(thread)
        try:
            if interact is not None:
                outcome = _start_interaction(interact, name, pid, process)
                if not wait([outcome], timeout=max(0, deadline - monotonic())).done:
                    raise subprocess.TimeoutExpired(command, timeout)
                outcome.result()
            remaining_ms = ceil((deadline - monotonic()) * 1000)
            if remaining_ms <= 0 or win32event.WaitForSingleObject(process, remaining_ms) == win32event.WAIT_TIMEOUT:
                raise subprocess.TimeoutExpired(command, timeout)
        except BaseException:
            win32job.TerminateJobObject(job, 1)
            # Give Windows a bounded interval to release the probe's log and screenshot files.
            win32event.WaitForSingleObject(process, 1000)
            raise
        status = win32process.GetExitCodeProcess(process)
        if status:
            raise subprocess.CalledProcessError(status, command)


def run_godot(command, cwd, timeout=240, *, interact=None, env=None):
    """Return the Godot log, including probe markers printed by the GUI executable."""
    engine, *args = command
    engine = Path(engine)
    if os.name == "nt" and engine.name.lower().endswith("_console.exe"):
        # Bind the engine itself, since the console wrapper starts another process.
        engine = engine.with_name(engine.name[:-len("_console.exe")] + ".exe")
    with tempfile.TemporaryDirectory(prefix="yio-capture-") as scratch:
        flags = args[:args.index("--")] if "--" in args else args
        if "--log-file" in flags:
            log = Path(cwd) / flags[flags.index("--log-file") + 1]
        else:
            log = Path(scratch) / "godot.log"
            args = ["--log-file", log, *args]
        command = [engine, *args]
        try:
            if os.name == "nt":
                run_on_windows_desktop(command, cwd, timeout, interact=interact, env=env)
            elif sys.platform.startswith("linux"):
                subprocess.run(command, cwd=cwd, env=env, stdout=subprocess.DEVNULL, timeout=timeout, check=True)
            else:
                raise RuntimeError("The capture runner supports Windows and Linux")
        except (subprocess.CalledProcessError, subprocess.TimeoutExpired) as exc:
            if log.is_file():
                exc.output = log.read_text(encoding="utf-8", errors="replace")
                exc.add_note(exc.output)
            raise
        return log.read_text(encoding="utf-8", errors="replace")


def verify_render(cli, game, engine, *arguments):
    if os.name != "nt":
        return subprocess.call([cli, "--root", game, "verify", "--godot", engine, *arguments])
    # Released versions of yio verify take a single executable path for --godot.
    # Route that exact child through the capture runner, even if the CLI starts it with fresh handles.
    with tempfile.TemporaryDirectory(prefix="yio-verify-") as directory:
        shim = Path(directory) / "godot.cmd"
        shim.write_text('@echo off\n"%YIO_CAPTURE_PYTHON%" "%YIO_CAPTURE_SCRIPT%" "%YIO_CAPTURE_ENGINE%" %*\n')
        env = dict(os.environ, YIO_CAPTURE_PYTHON=sys.executable,
                   YIO_CAPTURE_SCRIPT=str(Path(__file__).resolve()), YIO_CAPTURE_ENGINE=str(engine))
        return subprocess.call([cli, "--root", game, "verify", "--godot", shim, *arguments], env=env)


if __name__ == "__main__":
    if len(sys.argv) < 2:
        sys.exit("Usage: godot_capture.py ENGINE [GODOT_ARGS...] or --verify CLI GAME ENGINE [VERIFY_ARGS...]")
    if sys.argv[1:2] == ["--verify"]:
        sys.exit(verify_render(*sys.argv[2:]))
    try:
        output = run_godot(sys.argv[1:], Path.cwd())
    except subprocess.CalledProcessError as error:
        sys.stderr.buffer.write((error.output or str(error)).encode("utf-8"))
        sys.exit(error.returncode)
    sys.stdout.buffer.write(output.encode("utf-8"))
