"""Export the #40 I02 consumer with a standard Android debug template."""

import hashlib
import json
import os
from pathlib import Path
import runpy
import shutil
import subprocess
import sys
import tempfile
from zipfile import ZipFile

from desktop_input_game import install, REPO
from godot_capture import run_godot

PACKAGE = "org.yio.inputreplay"


def sha(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def export(args):
    version = (REPO / ".godot-version").read_text().strip()
    engine = subprocess.check_output([args.godot, "--headless", "--version"], text=True).strip()
    if not engine.startswith(version + ".") or "mono" in engine:
        raise ValueError(f"Expected standard Godot {version}, got {engine}")
    args.out.mkdir(parents=True, exist_ok=True)
    template = args.templates / "android_debug.apk"
    sdk, java = (Path(os.environ[name]) for name in ("ANDROID_HOME", "JAVA_HOME"))
    exporter = runpy.run_path(str(REPO / "tools/export-android.py"))
    with tempfile.TemporaryDirectory(prefix="yio-android-input-") as tmp:
        scratch = Path(tmp)
        game = scratch / "game"
        install(args.kit, game)
        project = game / "project.godot"
        settings = project.read_text(encoding="utf-8").replace(
            "[rendering]", '[rendering]\nrenderer/rendering_method.mobile="gl_compatibility"\n'
            "textures/vram_compression/import_etc2_astc=true"
        ).replace("[display]", "[display]\nwindow/handheld/orientation=0")
        project.write_text(settings, encoding="utf-8")
        probe = Path(__file__).with_name("android_input_probe.gd")
        shutil.copy2(probe, game / probe.name)
        scene = game / "probe.tscn"
        scene.write_text(scene.read_text().replace('path="res://probe.gd"', f'path="res://{probe.name}"'))
        env = os.environ.copy()
        cache = REPO / "target/android-build"
        key = exporter["debug_keystore"](cache, java, env)
        exporter["settings"](scratch, sdk, java, key, version, env)
        android = game / "addons/yio/bin/android"
        library = android / args.abi / "libyio_godot.so"
        if args.library:
            library.parent.mkdir(exist_ok=True, parents=True)
            shutil.copy2(args.library, library)
        elif not library.exists():
            exporter["build_native"](sdk, [args.abi], android, cache, managed=False)
        preset = (
            '[preset.0]\nname="Android"\nplatform="Android"\nrunnable=true\nexport_filter="all_resources"\n'
            'include_filter=""\nexclude_filter=""\n[preset.0.options]\n'
            f'custom_template/debug={json.dumps(template.as_posix())}\n'
            f'package/unique_name="{PACKAGE}"\ngradle_build/use_gradle_build=false\n'
            + "".join(f"architectures/{abi}={str(abi == args.abi).lower()}\n"
                      for abi in ("armeabi-v7a", "arm64-v8a", "x86", "x86_64"))
        )
        (game / "export_presets.cfg").write_text(preset, encoding="utf-8")
        godot = [args.godot, "--headless", "--path", game]
        run_godot([*godot, "--import", "--frame-delay", "1000"], game, env=env)
        product = scratch / "I02.apk"
        run_godot([*godot, "--log-file", args.out / "export.log", "--export-debug", "Android", product],
                  game, env=env)
        with ZipFile(product) as apk:
            assert "assets/yio/museum/I02.json" in apk.namelist()
            assert hashlib.sha256(apk.read(f"lib/{args.abi}/libyio_godot.so")).hexdigest() == sha(library)
            assert not any("/mono/" in name for name in apk.namelist())
            addon = json.loads(apk.read("assets/addons/yio/package.json"))
        build = dict(godot=engine, template=template.name, templateSha256=sha(template), abi=args.abi,
                     librarySha256=sha(library), apkSha256=sha(product), addon=addon,
                     fixtureRevision=subprocess.check_output(["git", "-c", f"safe.directory={REPO.as_posix()}",
                                                              "rev-parse", "HEAD"], cwd=REPO, text=True).strip(),
                     command=sys.argv[1:])
        shutil.copy2(product, args.out / "I02.apk")
        (args.out / "build.json").write_text(json.dumps(build, indent=2) + "\n", encoding="utf-8")
