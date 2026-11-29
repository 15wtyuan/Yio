"""Exercise the standalone packer, its Windows shortcuts and external PNG entry point."""
import ctypes
from ctypes import wintypes
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import time
from PIL import ImageGrab

kit, godot, evidence = map(lambda x: Path(x).resolve(), sys.argv[1:])
repo = Path(__file__).resolve().parents[2]
evidence.mkdir(exist_ok=True, parents=True)
u = ctypes.windll.user32
kernel = ctypes.windll.kernel32
u.SetProcessDPIAware()
u.FindWindowW.argtypes = [wintypes.LPCWSTR, wintypes.LPCWSTR]
u.FindWindowW.restype = wintypes.HWND
u.SendMessageW.argtypes = [wintypes.HWND, wintypes.UINT, wintypes.WPARAM, wintypes.LPARAM]
u.GetForegroundWindow.restype = wintypes.HWND
u.SetForegroundWindow.argtypes = [wintypes.HWND]
u.SetActiveWindow.argtypes = [wintypes.HWND]
u.SetActiveWindow.restype = wintypes.HWND
u.GetWindowThreadProcessId.argtypes = [wintypes.HWND, ctypes.POINTER(wintypes.DWORD)]
u.WaitForInputIdle.argtypes = [wintypes.HANDLE, wintypes.DWORD]
kernel.OpenProcess.argtypes = [wintypes.DWORD, wintypes.BOOL, wintypes.DWORD]
kernel.OpenProcess.restype = wintypes.HANDLE
kernel.CloseHandle.argtypes = [wintypes.HANDLE]
u.FindWindowExW.argtypes = [wintypes.HWND, wintypes.HWND, wintypes.LPCWSTR, wintypes.LPCWSTR]
u.FindWindowExW.restype = wintypes.HWND
u.GetFocus.restype = wintypes.HWND
u.GetKeyState.restype = ctypes.c_short
input_methods = set()

def until(get, description, seconds=18):
    start = time.monotonic()
    while time.monotonic() - start < seconds:
        value = get()
        if value: return value
        time.sleep(.08)
    raise RuntimeError(description)


def activate_packer(hwnd):
    # A one-file PyInstaller executable starts a child process that owns the Tk window.
    pid = wintypes.DWORD()
    target_thread = u.GetWindowThreadProcessId(hwnd, ctypes.byref(pid))
    process = kernel.OpenProcess(0x100000 | 0x0400, False, pid.value)  # SYNCHRONIZE | PROCESS_QUERY_INFORMATION
    if not process:
        raise ctypes.WinError()
    try:
        if u.WaitForInputIdle(process, 5000) != 0:
            raise RuntimeError("The packer window did not become ready for keyboard input")
    finally:
        kernel.CloseHandle(process)

    caller = kernel.GetCurrentThreadId()
    foreground = u.GetForegroundWindow()
    foreground_thread = u.GetWindowThreadProcessId(foreground, None) if foreground else 0
    attached = []
    try:
        for thread in {foreground_thread, target_thread} - {0, caller}:
            if u.AttachThreadInput(caller, thread, True):
                attached.append(thread)
        u.SetForegroundWindow(hwnd)
        u.SetActiveWindow(hwnd)
    finally:
        for thread in reversed(attached):
            u.AttachThreadInput(caller, thread, False)
    time.sleep(.6)


def window_key(hwnd, vk, ctrl):
    thread = u.GetWindowThreadProcessId(hwnd, None)
    caller = kernel.GetCurrentThreadId()
    if not u.AttachThreadInput(caller, thread, True):
        raise RuntimeError("Could not attach to the test packer's input queue")
    state = (ctypes.c_ubyte * 256)()
    try:
        if not u.GetKeyboardState(state):
            raise RuntimeError("Could not read the packer's keyboard state")
        keys = (ctypes.c_ubyte * 256).from_buffer_copy(state)
        # Tk binds lowercase Ctrl+d/s/b. Clear Shift, Ctrl, Alt and Caps Lock only in this input queue.
        for modifier in (0x10, 0x11, 0x12, 0x14, *range(0xA0, 0xA6)):
            keys[modifier] = 0
        if ctrl:
            keys[0x11] = keys[0xA2] = 0x80
        u.SetKeyboardState(keys)
        target = u.GetFocus() or u.FindWindowExW(hwnd, None, "TkChild", None) or hwnd
        if u.GetWindowThreadProcessId(target, None) != thread:
            target = hwnd
        scan = u.MapVirtualKeyW(vk, 0) << 16
        u.PostMessageW(target, 0x0100, vk, scan | 1)
        time.sleep(.11)
        u.PostMessageW(target, 0x0101, vk, scan | 0xc0000001)
        time.sleep(.08)
    finally:
        u.SetKeyboardState(state)
        u.AttachThreadInput(caller, thread, False)


def key(hwnd, vk, ctrl=False):
    if u.GetForegroundWindow() != hwnd:
        u.SetForegroundWindow(hwnd)
    if u.GetForegroundWindow() != hwnd or u.GetKeyState(0x14) & 1:
        input_methods.add("window messages")
        window_key(hwnd, vk, ctrl)
        return
    input_methods.add("foreground keyboard")
    if ctrl: u.keybd_event(0x11, 0, 0, 0)
    u.keybd_event(vk, 0, 0, 0); u.keybd_event(vk, 0, 2, 0)
    if ctrl: u.keybd_event(0x11, 0, 2, 0)
    time.sleep(.09)


def focus_design_width(hwnd):
    key(hwnd, ord("D"), True)
    # Tk applies the focus and selection after its shortcut callback returns.
    time.sleep(.4)


def digest_tree(folder):
    return {str(p.relative_to(folder)):hashlib.sha256(p.read_bytes()).hexdigest()
            for p in folder.rglob("*") if p.is_file()}


with tempfile.TemporaryDirectory(prefix="yio-desktop-") as tmp:
    root = Path(tmp)
    game = Path(tempfile.mkdtemp(prefix="harbor-", dir=root))
    window_title = f"Yio 资源打包器 · {game.name}"
    (game/"project.godot").write_text('config_version=5\n[application]\nrun/main_scene="res://probe.tscn"\n[display]\nwindow/size/viewport_width=320\nwindow/size/viewport_height=100\n[rendering]\nrenderer/rendering_method="gl_compatibility"\n')
    (game/"probe.tscn").write_text('[gd_scene load_steps=2 format=3]\n[ext_resource type="Script" path="res://probe.gd" id="1"]\n[node name="Probe" type="Node2D"]\nscript = ExtResource("1")\n')
    script=(repo/"tests/consumer/asset_probe.gd").read_text(encoding="utf-8")
    script=script.replace('for key in ["icons/a.png","icons/b.png","icons/a.png"]:',
        'var chosen := "icons/lantern.png" if library._sprites.has("icons/lantern.png") else "icons/a.png"\n\tfor key in [chosen,"icons/b.png",chosen]:')
    (game/"probe.gd").write_text(script,encoding="utf-8")
    def cli(*args):
        proc=subprocess.run([kit/"yio.exe","--json","--root",game,*args],capture_output=True,encoding="utf-8",check=True)
        return json.loads(proc.stdout)
    def run_game(label):
        proc=subprocess.run([godot,"--path",game,"--rendering-method","gl_compatibility","--quit-after","180",
            "--log-file",root/(label+".log"),"--",evidence/(label+".png")],capture_output=True,encoding="utf-8",check=True,timeout=35)
        return json.loads(next(s[11:] for s in proc.stdout.splitlines() if s.startswith("YIO_ASSETS ")))
    cli("init")
    icons=game/"ui/icons";icons.mkdir()
    for src,dest in [("moss","a"),("amber","b")]:
        shutil.copy(repo/f"tests/consumer/assets/{src}.png",icons/(dest+".png"))
    shutil.copy(repo/"tests/consumer/assets/sky.png",root/"lantern.png")
    shutil.copy(repo/"examples/showcase/ui/res/fonts/DejaVuSans.ttf",game/"ui/main.ttf")
    cli("atlas","set","items","--dir","icons","--standalone","--size","32","--padding","2")
    cli("font","set","Interface","main.ttf","--default")
    cli("design","320","100","letterbox");cli("build");before=run_game("before")
    log=root/"packer.jsonl"
    proc=subprocess.Popen([kit/"yio-packer.exe","--workspace",game,"--log-file",log],
                          cwd=root,env=dict(os.environ,YIO_PACKER_STATE=str(root/"recent.json")))
    hwnd=None
    try:
        hwnd=until(lambda:u.FindWindowW(None,window_title),"Standalone packer did not open")
        activate_packer(hwnd)
        focus_design_width(hwnd)
        for char in "360": key(hwnd,ord(char))
        key(hwnd,ord("S"),True)
        until(lambda:cli("list")["design"]["w"]==360, "GUI design did not reach CLI")
        u.PostMessageW(hwnd,0x10,0,0);proc.wait(timeout=8);hwnd=None
        proc=subprocess.Popen([kit/"yio-packer.exe","--import-image",root/"lantern.png","--log-file",log],
                              cwd=root,env=dict(os.environ,YIO_PACKER_STATE=str(root/"recent.json")))
        hwnd=until(lambda:u.FindWindowW(None,window_title),"Recent workspace did not reopen")
        until(lambda:(icons/"lantern.png").is_file(),"GUI image import")
        assert (icons/"lantern.png").read_bytes()==(root/"lantern.png").read_bytes()
        activate_packer(hwnd)
        key(hwnd,ord("B"),True)
        until(lambda:log.exists() and '"command": "build"' in log.read_text(encoding="utf-8"),"GUI build")
        assert json.loads(log.read_text(encoding="utf-8").splitlines()[-1])["exit"]==0
        def hashes():
            library=game/"yio_resources"
            return digest_tree(library/json.loads((library/"active.json").read_text())["root"])
        gui=hashes();cli("build");assert gui==hashes()
        after=run_game("after")
        assert before["samples"][0]["pixel"]!=after["samples"][0]["pixel"]
        cli("design","400","100","letterbox")
        key(hwnd,0x74)
        focus_design_width(hwnd)
        ImageGrab.grab(window=hwnd).save(evidence/"desktop.png")
        recent = Path(json.loads((root/"recent.json").read_text(encoding="utf-8"))[0])
        same_workspace = recent.samefile(game)
        assert same_workspace, (recent, game)
        report={"input":sorted(input_methods),"version":cli("version")["cli"],"guiWidthReadByCli":360,"cliWidthAfterRefresh":400,
                "matchingFiles":len(gui),"before":before["samples"][0]["pixel"],"after":after["samples"][0]["pixel"],
                "font":after["font"],"recent":same_workspace,"recentPaths":{"saved":str(recent),"opened":str(game)}}
        (evidence/"desktop.json").write_text(json.dumps(report,indent=2),encoding="utf-8")
        print("YIO_DESKTOP_OK",report)
    finally:
        if hwnd:u.PostMessageW(hwnd,0x10,0,0)
        try:proc.wait(timeout=8)
        except subprocess.TimeoutExpired:proc.terminate()
