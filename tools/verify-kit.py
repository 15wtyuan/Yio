"""Check the distributed files. Sealing also exercises an independent managed installation."""
import argparse
import ctypes
import hashlib
import json
import os
from pathlib import Path
import platform
import runpy
import subprocess
import tempfile

parser=argparse.ArgumentParser()
parser.add_argument("kit",type=Path)
parser.add_argument("--seal",metavar="VERSION")
parser.add_argument("--godot")
parser.add_argument("--revision")
args=parser.parse_args()
kit=args.kit.resolve()
cli=kit/("yio.exe" if os.name=="nt" else "yio")


def call(*args):
    p=subprocess.run([cli,"--json",*args],capture_output=True,encoding="utf-8",check=True)
    return json.loads(p.stdout)


def hashes():
    return {p.relative_to(kit).as_posix():hashlib.sha256(p.read_bytes()).hexdigest() for p in sorted(kit.rglob("*"))
            if p.is_file() and p.name!="release.json"}


version=call("version")["cli"]
if args.seal:
    from PyInstaller.archive.readers import CArchiveReader
    gui=kit/("yio-packer.exe" if os.name=="nt" else "yio-packer")
    assert CArchiveReader(str(gui)).extract("packer-version.txt").decode().strip()==args.seal==version
    native=ctypes.CDLL(str(kit/("yio_godot.dll" if os.name=="nt" else "libyio_godot.so")))
    native.yio_release_version.restype=ctypes.c_char_p
    assert native.yio_release_version().decode()==version
    if (kit/"android").is_dir():
        android = runpy.run_path(str(Path(__file__).with_name("export-android.py")))
        for abi in android["ABIS"]:
            with (kit/"android"/abi/"libyio_godot.so").open("rb") as library:
                android["verify_native"](library, abi)
    release=dict(version=version,godot=args.godot,platform=platform.system(),arch=platform.machine(),
                 revision=args.revision,android=(kit/"android").is_dir(),files=hashes())
    (kit/"release.json").write_text(json.dumps(release,ensure_ascii=False,indent=2)+"\n",encoding="utf-8")
    with tempfile.TemporaryDirectory(prefix="yio-kit-consumer-") as d:
        game=Path(d)
        (game/"project.godot").write_text("config_version=5\n")
        call("--root",game,"init","--dotnet")
        package=game/"addons/yio"
        meta=json.loads((package/"package.json").read_bytes())
        assert meta["version"]==version and meta["godot"]==args.godot and meta["dotnet"]
        assert (game/".yio/使用说明.md").read_bytes()==(kit/"使用说明.md").read_bytes()
        assert (package/"fence.md").read_bytes()==(kit/"fence.md").read_bytes()
        assert (package/"plugin.cfg").is_file() and (package/"dotnet/Yio.props").is_file()
        for p in (package/"bin").rglob("*"):
            if p.is_file(): assert p.read_bytes()==(kit/p.relative_to(package/"bin")).read_bytes()
        call("--root",game,"check")
release=json.loads((kit/"release.json").read_bytes())
assert release["version"]==version and hashes()==release["files"],"Kit files differ from release.json"
print(f"YIO_KIT_OK {version} {len(release['files'])} files")
