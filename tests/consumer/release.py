"""Upgrade an independent game and verify a Godot desktop export from a different cwd."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import time
from xml.sax.saxutils import escape
from godot_capture import run_godot

parser=argparse.ArgumentParser()
for name in ("kit","previous","godot","templates","evidence"):
    parser.add_argument(name,type=lambda p:Path(p).resolve())
parser.add_argument("--designer-browser")
parser.add_argument("--work",type=lambda p:Path(p).resolve())
arg=parser.parse_args()
windows=os.name=="nt"
repo=Path(__file__).resolve().parents[2]
out=arg.evidence;out.mkdir(exist_ok=True,parents=True)
scratch=arg.work or Path(tempfile.mkdtemp(prefix="yio-export-"))
scratch.mkdir(exist_ok=True,parents=True)
game=scratch/"harbor";game.mkdir(exist_ok=True)
dest=scratch/"exported";dest.mkdir(exist_ok=True)
run=scratch/"launch";run.mkdir(exist_ok=True)
exe="yio.exe" if windows else "yio"
old,new=arg.previous/exe,arg.kit/exe


def cmd(args,cwd=game,expect=0):
    p=subprocess.run(list(map(str,args)),cwd=cwd,capture_output=True,encoding="utf-8",errors="replace",timeout=360)
    if p.returncode!=expect:
        raise RuntimeError(f"{args[0]} returned {p.returncode}, expected {expect}\n{p.stdout[-3500:]}\n{p.stderr[-3500:]}")
    return p.stdout


def cli(binary,*args,expect=0,root=game):
    return json.loads(cmd([binary,"--json","--root",root,*args],expect=expect))


def digest(paths):
    return {str(p.relative_to(game)):hashlib.sha256(p.read_bytes()).hexdigest() for p in paths}


game.joinpath("project.godot").write_text('config_version=5\n[application]\nconfig/name="YioExportAcceptance"\nrun/main_scene="res://probe.tscn"\nconfig/features=PackedStringArray("4.7", "C#")\n[display]\nwindow/size/viewport_width=320\nwindow/size/viewport_height=180\n[rendering]\nrenderer/rendering_method="gl_compatibility"\n')
cli(old,"init","--dotnet")
ui=game/"ui";icons=ui/"icons";icons.mkdir(exist_ok=True)
for name,src in [("a","moss"),("b","amber")]:
    shutil.copy(repo/f"tests/consumer/assets/{src}.png",icons/(name+".png"))
shutil.copy(repo/"tests/consumer/managed/main.html",ui/"main.html")
shutil.copy(repo/"examples/showcase/ui/res/fonts/DejaVuSans.ttf",ui/"main.ttf")
shutil.copy(repo/"tests/consumer/managed/ExportProbe.cs",game/"ExportProbe.cs")
(game/"probe.tscn").write_text((repo/"tests/consumer/managed/probe.tscn").read_text().replace("GameProbe","ExportProbe"))
(game/"ART.md").write_text("Harbor green for inventory, amber for a collected item.\n")
cli(old,"atlas","set","icons","--dir","icons","--size","64")
cli(old,"font","set","Interface","main.ttf","--default")
cli(old,"design","320","180","letterbox");cli(old,"build")
if arg.designer_browser:
    from playwright.sync_api import sync_playwright
    source=ui/"main.html"
    source.write_text(source.read_text(encoding="utf-8").replace("</style>",
        ".action.chosen{background-color:#477a62;border-width:2px;border-style:solid;border-color:#284b3a}</style>"),encoding="utf-8")
    (ui/"main.preview.js").write_text("""document.addEventListener('DOMContentLoaded',()=>{
      const button=document.querySelector('#collect');
      let owned=0;
      button.onclick=()=>{button.classList.add('chosen');document.querySelector('#count').textContent='Items '+(++owned);
        document.querySelector('#item').src='icons/b.png';};
    });""",encoding="utf-8")
    (game/"ART.md").write_text("Harbor inventory uses green panels and amber for collected items.\n",encoding="utf-8")
    with sync_playwright() as runner:
        browser=runner.chromium.launch(executable_path=arg.designer_browser)
        try:
            for revision,expected in [("initial","rgb(71, 122, 98)"),("revised","rgb(212, 164, 78)")]:
                if revision=="revised":
                    source.write_text(source.read_text(encoding="utf-8").replace("#477a62","#d4a44e").replace("#284b3a","#ffe0a4"),encoding="utf-8")
                preview=cli(old,"preview","main")["path"]
                view=browser.new_page(viewport={"width":320,"height":180})
                view.goto(Path(preview).as_uri());button=view.locator("#collect");button.click()
                assert button.evaluate("e=>getComputedStyle(e).backgroundColor")==expected
                assert view.locator("#count").inner_text()=="Items 1"
                view.screenshot(path=out/("designer-"+revision+".png"));view.close()
        finally:browser.close()
    cli(old,"check");cli(old,"build")
preserved=[ui/"main.html",ui/"main.ttf",ui/"yio.workspace.json",icons/"a.png",icons/"b.png",
           game/"ExportProbe.cs",game/"ART.md",game/"probe.tscn"]
if arg.designer_browser:preserved.append(ui/"main.preview.js")
projection=game/"addons/yio/dotnet/shared/core/Projection"
projection.mkdir(parents=True,exist_ok=True)
game_note=projection/"studio.txt"
game_note.write_text("Game-owned addon notes",encoding="utf-8")
preserved.append(game_note)
retired=projection/"RouteEventCore.cs"
retired_source=retired.read_bytes() if retired.is_file() else None
prior=digest(preserved)
old_version=cli(old,"version")["cli"];new_version=cli(new,"version")["cli"]
if old_version!=new_version:
    assert "upgrade" in cli(new,"list",expect=2)["error"]
cli(new,"upgrade");assert digest(preserved)==prior
assert not retired.exists()
if retired_source is not None:
    # An interrupted manual copy can leave just the retired file in an otherwise current addon.
    retired.write_bytes(retired_source)
    uid=retired.with_suffix(".cs.uid")
    uid.write_text("uid://acceptance",encoding="utf-8")
    cli(new,"upgrade")
    assert not retired.exists() and not uid.exists() and digest(preserved)==prior
cli(new,"build")
broken=scratch/"incomplete";broken.mkdir(exist_ok=True)
shutil.copy(new,broken/exe)
missing=cli(broken/exe,"upgrade",expect=2)["error"]
assert "yio_godot" in missing and digest(preserved)==prior
feed=arg.godot.parent/"GodotSharp/Tools/nupkgs"
(game/"NuGet.Config").write_text(f'<configuration><packageSources><clear/><add key="Godot" value="{escape(str(feed))}"/><add key="nuget.org" value="https://api.nuget.org/v3/index.json"/></packageSources></configuration>')
platform="Windows Desktop" if windows else "Linux"
template="windows_debug_x86_64.exe" if windows else "linux_debug.x86_64"
(game/"export_presets.cfg").write_text(f'''[preset.0]
name="Desktop"
platform="{platform}"
runnable=true
export_filter="all_resources"
include_filter=""
exclude_filter=""
export_path=""
[preset.0.options]
custom_template/debug="{(arg.templates/template).as_posix()}"
binary_format/architecture="x86_64"
texture_format/s3tc_bptc=true
application/modify_resources=false
''')
cmd(["dotnet","build","YioGame.csproj","--nologo","-v:q"])
# Give Godot's editor documentation thread time to finish on a cold extension scan.
run_godot([arg.godot,"--headless","--path",game,"--import","--frame-delay","1000","--log-file",scratch/"import.log"],game)
gamebin=dest/("Harbor.exe" if windows else "Harbor.x86_64")
run_godot([arg.godot,"--headless","--path",game,"--log-file",scratch/"export.log","--export-debug","Desktop",gamebin],game)
assert gamebin.is_file() and (dest/("yio_godot.dll" if windows else "libyio_godot.so")).is_file()
assert not (dest/("yio_ffi_c.dll" if windows else "libyio_ffi_c.so")).exists()
ready=run/"ready.json";ready.unlink(missing_ok=True)
args=[gamebin,"--rendering-method","gl_compatibility","--log-file",scratch/"game.log","--",run]


def click_export(desktop, pid, process):
    import win32event
    import win32gui
    import win32process

    for _ in range(400):
        if ready.is_file() or win32event.WaitForSingleObject(process, 50) != win32event.WAIT_TIMEOUT:
            break
    if not ready.is_file():
        raise RuntimeError("Exported game did not become ready: " + str(scratch / "game.log"))
    point = json.loads(ready.read_bytes())
    # The IME can create other visible windows in the game's process.
    hwnd = point["hwnd"]
    if (hwnd not in desktop.EnumDesktopWindows() or not win32gui.IsWindowVisible(hwnd)
            or win32process.GetWindowThreadProcessId(hwnd)[1] != pid):
        raise RuntimeError("Could not find the exported game's window on its private desktop")
    xy = int(point["x"]) | (int(point["y"]) << 16)
    for message, state in [(0x200, 0), (0x201, 1), (0x202, 0)]:
        win32gui.PostMessage(hwnd, message, state, xy)
        time.sleep(.15)


if windows:
    run_godot(args, scratch, timeout=35, interact=click_export)
else:
    run_godot([*args, "--engine-input"], scratch, timeout=55)
assert ready.is_file()
report=json.loads((run/"export.json").read_bytes())
assert report["native"]==new_version
assert report["fontHash"]==prior["ui"+os.sep+"main.ttf"]
for p in run.glob("export-*.png"):shutil.copy(p,out/p.name)
if arg.designer_browser:
    from PIL import Image
    with Image.open(run/"export-after.png") as frame:
        assert frame.convert("RGB").getpixel((20,22))==(212,164,78)
    report["designerRevision"]={"initial":"#477a62","revised":"#d4a44e","gameLabel":"Items 1"}
report.update(previous=old_version,version=new_version,preservedFiles=len(prior),
              missingRuntimeDiagnostic="yio_godot" in missing,input="Windows mouse messages" if windows else "Godot input events")
(out/"release.json").write_text(json.dumps(report,indent=2)+"\n",encoding="utf-8")
print("YIO_EXPORT_OK",report)
if not arg.work:shutil.rmtree(scratch)
