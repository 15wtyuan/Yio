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
u.SetProcessDPIAware()
u.FindWindowW.argtypes = [wintypes.LPCWSTR, wintypes.LPCWSTR]
u.FindWindowW.restype = wintypes.HWND
u.SendMessageW.argtypes = [wintypes.HWND, wintypes.UINT, wintypes.WPARAM, wintypes.LPARAM]
u.GetForegroundWindow.restype = wintypes.HWND
u.GetAncestor.restype = wintypes.HWND
u.WindowFromPoint.argtypes = [wintypes.POINT]
u.WindowFromPoint.restype = wintypes.HWND
u.SetWindowPos.argtypes = [wintypes.HWND, wintypes.HWND, ctypes.c_int, ctypes.c_int,
                           ctypes.c_int, ctypes.c_int, wintypes.UINT]

def until(get, description, seconds=18):
    start = time.monotonic()
    while time.monotonic() - start < seconds:
        value = get()
        if value: return value
        time.sleep(.08)
    raise RuntimeError(description)


def focus_packer(hwnd):
    if u.GetForegroundWindow() == hwnd:
        return
    until(lambda: u.IsWindowVisible(hwnd), "Packer window is not visible")
    if u.SetForegroundWindow(hwnd) and u.GetForegroundWindow() == hwnd:
        return

    # Windows can decline programmatic focus. Click only the packer's verified title bar.
    keep_geometry = 0x0001 | 0x0002 | 0x0010  # SWP_NOSIZE | SWP_NOMOVE | SWP_NOACTIVATE
    u.SetWindowPos(hwnd, -1, 0, 0, 0, 0, keep_geometry)  # HWND_TOPMOST
    try:
        bounds = wintypes.RECT()
        if not u.GetWindowRect(hwnd, ctypes.byref(bounds)):
            raise RuntimeError("Could not locate packer window")
        title = wintypes.POINT((bounds.left + bounds.right) // 2,
                               bounds.top + u.GetSystemMetrics(4) // 2 + u.GetSystemMetrics(33))
        point = (title.x & 0xffff) | ((title.y & 0xffff) << 16)
        until(lambda: u.WindowFromPoint(title) == hwnd and
              u.SendMessageW(hwnd, 0x0084, 0, point) == 2, "Packer title bar is covered", 3)
        previous = wintypes.POINT()
        if not u.GetCursorPos(ctypes.byref(previous)) or not u.SetCursorPos(title.x, title.y):
            raise RuntimeError("Could not reach packer title bar")
        try:
            if u.WindowFromPoint(title) == hwnd:
                u.mouse_event(0x0002, 0, 0, 0, 0)
                u.mouse_event(0x0004, 0, 0, 0, 0)
            until(lambda: u.GetForegroundWindow() == hwnd, "Could not focus packer", 3)
        finally:
            u.SetCursorPos(previous.x, previous.y)
    finally:
        u.SetWindowPos(hwnd, -2, 0, 0, 0, 0, keep_geometry)  # HWND_NOTOPMOST


def key(hwnd, vk, ctrl=False):
    focus_packer(hwnd)
    if ctrl: u.keybd_event(0x11, 0, 0, 0)
    u.keybd_event(vk, 0, 0, 0); u.keybd_event(vk, 0, 2, 0)
    if ctrl: u.keybd_event(0x11, 0, 2, 0)
    time.sleep(.09)


def digest_tree(folder):
    return {str(p.relative_to(folder)):hashlib.sha256(p.read_bytes()).hexdigest()
            for p in folder.rglob("*") if p.is_file()}


with tempfile.TemporaryDirectory(prefix="yio-desktop-") as tmp:
    root=Path(tmp); game=root/"harbor"; game.mkdir()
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
        hwnd=until(lambda:u.FindWindowW(None,"Yio 资源打包器 · harbor"),"Standalone packer did not open")
        key(hwnd,ord("D"),True)
        for char in "360": key(hwnd,ord(char))
        key(hwnd,ord("S"),True)
        until(lambda:cli("list")["design"]["w"]==360, "GUI design did not reach CLI")
        u.PostMessageW(hwnd,0x10,0,0);proc.wait(timeout=8);hwnd=None
        proc=subprocess.Popen([kit/"yio-packer.exe","--import-image",root/"lantern.png","--log-file",log],
                              cwd=root,env=dict(os.environ,YIO_PACKER_STATE=str(root/"recent.json")))
        hwnd=until(lambda:u.FindWindowW(None,"Yio 资源打包器 · harbor"),"Recent workspace did not reopen")
        until(lambda:(icons/"lantern.png").is_file(),"GUI image import")
        assert (icons/"lantern.png").read_bytes()==(root/"lantern.png").read_bytes()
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
        key(hwnd,0x74);key(hwnd,ord("D"),True)
        rect=wintypes.RECT();u.GetWindowRect(hwnd,ctypes.byref(rect))
        ImageGrab.grab((rect.left,rect.top,rect.right,rect.bottom),all_screens=True).save(evidence/"desktop.png")
        report={"version":cli("version")["cli"],"guiWidthReadByCli":360,"cliWidthAfterRefresh":400,
                "matchingFiles":len(gui),"before":before["samples"][0]["pixel"],"after":after["samples"][0]["pixel"],
                "font":after["font"],"recent":json.loads((root/"recent.json").read_text(encoding="utf-8"))[0].endswith("harbor")}
        (evidence/"desktop.json").write_text(json.dumps(report,indent=2),encoding="utf-8")
        print("YIO_DESKTOP_OK",report)
    finally:
        if hwnd:u.PostMessageW(hwnd,0x10,0,0)
        try:proc.wait(timeout=8)
        except subprocess.TimeoutExpired:proc.terminate()
