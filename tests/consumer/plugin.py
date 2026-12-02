"""Consume one sealed archive from an existing external standard Godot game."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
import re
import shutil
import subprocess
import tempfile
import time
from zipfile import ZipFile

from playwright.sync_api import sync_playwright
from godot_capture import run_godot
from page_export import check_retirement

PROBE = """extends Node

func _ready():
    var stage = load("res://addons/yio/stage.tscn").instantiate()
    stage.page_path = ""
    add_child(stage)
    if stage.load_page("res://yio/main.json") and stage.element("title").get("text") == "Field notebook":
        print("YIO_PLUGIN_OK ", ClassDB.instantiate("YioRuntime").runtime_version())
        if DisplayServer.get_name() == "headless":
            get_tree().quit()
    else:
        push_error("External game could not open the built notebook")
        get_tree().quit(1)
"""
WINDOWS = os.name == "nt"
EXE = "yio.exe" if WINDOWS else "yio"
LIB = "yio_godot.dll" if WINDOWS else "libyio_godot.so"
ABIS = ("arm64-v8a", "x86_64")


def run(command, cwd, expected=0, env=None):
    p = subprocess.run(list(map(str, command)), cwd=cwd, env=env, capture_output=True,
                       encoding="utf-8", errors="replace", timeout=240)
    log = p.stdout + p.stderr
    if p.returncode != expected:
        raise RuntimeError(f"{command} returned {p.returncode}, expected {expected}\n{log}")
    return p.stdout


def digest(path):
    with path.open("rb") as file:
        return hashlib.file_digest(file, "sha256").hexdigest()


def prepare(game, args):
    shutil.copyfile(Path(__file__).parent / "assets/compass.png", game / "icon.png")
    (game / "project.godot").write_text(
        'config_version=5\n[application]\nconfig/name="Yio plugin acceptance"\n'
        'config/icon="res://icon.png"\nrun/main_scene="res://main.tscn"\n'
        '[rendering]\nrenderer/rendering_method="gl_compatibility"\n'
        'renderer/rendering_method.mobile="gl_compatibility"\n'
        'textures/vram_compression/import_etc2_astc=true\n', encoding="utf-8")
    (game / "main.tscn").write_text(
        '[gd_scene load_steps=2 format=3]\n[ext_resource type="Script" path="res://main.gd" id="1"]\n'
        '[node name="Notebook" type="Node"]\nscript = ExtResource("1")\n', encoding="utf-8")
    (game / "main.gd").write_text(PROBE, encoding="utf-8")
    (game / "ART.md").write_text("The field notebook uses moss green.\n", encoding="utf-8")
    (game / "ui").mkdir()
    (game / "ui/main.html").write_text(
        '<!doctype html><html><head><meta charset="utf-8"><title>Field notebook</title>'
        '<style>#title { color: #477a62; }</style></head>'
        '<body><div><span id="title">Field notebook</span></div></body></html>', encoding="utf-8")
    owned = [game / name for name in ("ART.md", "main.tscn", "main.gd", "ui/main.html")]
    before = list(map(digest, owned))
    addon = game / "addons/yio"
    meta_path = addon / "package.json"
    previous = {}
    if args.previous:
        run([args.previous / EXE, "init"], game)
        previous = json.loads(meta_path.read_bytes())
    kits = game / ".yio/kits"
    expected = Path(str(args.archive) + ".sha256").read_text().split()[0]
    assert digest(args.archive) == expected, f"Wrong archive SHA-256: {args.archive}"
    shutil.unpack_archive(args.archive, kits)
    kit, = kits.iterdir()
    cli = kit / EXE

    def call(*command, expected=0):
        return json.loads(run([cli, "--json", *command], game, expected))

    def expect_upgrade(host, cli):
        for command in ("check", "build"):
            error = call(command, expected=2)["error"]
            assert host in error and cli in error and "yio upgrade" in error, error
        assert not (game / "yio_resources/active.json").exists()

    cli_version = call("version")
    version, page_format = cli_version["cli"], cli_version["page_format"]
    manifest = json.loads((kit / "release.json").read_bytes())
    assert version == manifest["version"] and manifest["android"]
    if previous:
        if previous["version"] != version:
            expect_upgrade(previous["version"], version)
        elif previous.get("revision") and previous["revision"] != manifest["revision"]:
            expect_upgrade(previous["revision"], manifest["revision"])
        elif previous.get("page_format") != page_format:
            expect_upgrade(f"host {previous.get('page_format', 'unreported')}", f"CLI {page_format}")
        else:
            call("check")
        call("upgrade")
    call("init")
    call("init")
    assert (game / ".yio/使用说明.md").is_file()
    meta = json.loads(meta_path.read_bytes())
    assert meta["revision"] == manifest["revision"] and meta["page_format"] == page_format
    loose_cli = game.parent / EXE
    shutil.copy2(cli, loose_cli)
    run([loose_cli, "check"], game)
    assert meta["version"] == version and not meta["dotnet"] and not (addon / "dotnet").exists()
    assert f'version="{version}"' in (addon / "plugin.cfg").read_text()
    meta_path.write_text(json.dumps({**meta, "version": "0.0.0"}))
    expect_upgrade("0.0.0", version)
    call("upgrade")
    prior_revision = "0" * 40
    meta_path.write_text(json.dumps({**meta, "revision": prior_revision}))
    expect_upgrade(prior_revision, manifest["revision"])
    meta_path.write_text(json.dumps({key: value for key, value in meta.items() if key != "revision"}))
    call("check")
    dev_metadata = {key: value for key, value in meta.items() if key not in ("revision", "page_format")}
    meta_path.write_text(json.dumps({**dev_metadata, "page_format": 1}))
    expect_upgrade("host 1", f"CLI {page_format}")
    meta_path.write_text(json.dumps(dev_metadata))
    expect_upgrade("host unreported", f"CLI {page_format}")
    call("upgrade")
    assert json.loads(meta_path.read_bytes()) == meta
    (addon / "bin" / LIB).unlink()
    missing = call("check", expected=2)["error"]
    assert LIB in missing and "upgrade" in missing
    call("upgrade")
    android = "android/arm64-v8a/libyio_godot.so"
    source = kit / android
    original = source.read_bytes()
    source.write_bytes(original + b"mismatch")
    assert "release.json" in call("upgrade", expected=2)["error"]
    assert digest(addon / "bin" / android) == manifest["files"][android]
    source.write_bytes(original)
    call("check")
    preview = call("preview", "main")["path"]
    with sync_playwright() as pw:
        browser = pw.chromium.launch(executable_path=args.browser)
        page = browser.new_page()
        page.goto(Path(preview).as_uri())
        assert page.locator("#title").inner_text() == "Field notebook"
        url = call("preview", "--serve")["url"]
        try:
            page.goto(url + "/ws/main.html")
            assert page.locator("#title").inner_text() == "Field notebook"
        finally:
            call("preview", "--stop")
        chromium = browser.version
        browser.close()
    call("build", "main")
    assert (game / "yio/main.pkg.bin").is_file() and not (game / "yio_resources/active.json").exists()
    call("build")
    assert (game / "yio_resources/active.json").is_file() and list(map(digest, owned)) == before
    names = [LIB, *(f"android/{abi}/libyio_godot.so" for abi in ABIS)]
    libraries = {name: digest(addon / "bin" / name) for name in names}
    assert all(manifest["files"][name] == value for name, value in libraries.items())
    return dict(version=version, revision=manifest["revision"], previous=previous.get("version"),
                previousRevision=previous.get("revision"), chromium=chromium,
                archive=args.archive.name, sha256=digest(args.archive),
                libraries=libraries, missingLibrary=missing, preserved=[p.name for p in owned])


def accept(args, game):
    report = prepare(game, args)
    marker = "YIO_PLUGIN_OK " + report["version"]
    engine = [args.godot, "--headless", "--path", game]
    game_log = run_godot([*engine, "--quit-after", "240"], game)
    banner = re.search(r"^Godot Engine v(\S+)", game_log, re.MULTILINE)
    assert banner and "mono" not in banner[1] and marker in game_log.splitlines(), game_log
    report["godot"] = banner[1]
    android = args.target == "android"
    if android:
        template = "android_debug.apk"
        target = "Android"
        options = ('gradle_build/use_gradle_build=false\npackage/unique_name="org.yio.notebook"\n'
                   'architectures/armeabi-v7a=false\narchitectures/arm64-v8a=true\n'
                   'architectures/x86=false\narchitectures/x86_64=true\n')
    else:
        target = "Windows Desktop" if WINDOWS else "Linux"
        template = "windows_debug_x86_64.exe" if WINDOWS else "linux_debug.x86_64"
        options = 'binary_format/architecture="x86_64"\napplication/modify_resources=false\n'
    output = args.out / ("Notebook.apk" if android else "Notebook.exe" if WINDOWS else "Notebook.x86_64")
    (game / "export_presets.cfg").write_text(
        f'[preset.0]\nname="Example"\nplatform="{target}"\nrunnable=true\n'
        'export_filter="all_resources"\ninclude_filter=""\nexclude_filter=""\n[preset.0.options]\n'
        f'custom_template/debug="{(args.templates / template).as_posix()}"\n' + options,
        encoding="utf-8")
    env = os.environ.copy()
    if android:
        import runpy
        repo = Path(__file__).resolve().parents[2]
        exporter = runpy.run_path(str(repo / "tools/export-android.py"))
        java, sdk = (Path(env[name]) for name in ("JAVA_HOME", "ANDROID_HOME"))
        key = exporter["debug_keystore"](repo / "target/android-build", java, env)
        exporter["settings"](game.parent, sdk, java, key, report["godot"], env)
    run_godot([*engine, "--import", "--frame-delay", "1000"], game, env=env)
    export_log = args.out / "export.log"
    export_log.unlink(missing_ok=True)
    run_godot([*engine, "--log-file", export_log, "--export-debug", "Example", output], game, env=env)
    if android:
        with ZipFile(output) as apk:
            for abi in ABIS:
                name = f"lib/{abi}/libyio_godot.so"
                assert hashlib.sha256(apk.read(name)).hexdigest() == report["libraries"][f"android/{abi}/libyio_godot.so"]
            for name in ("addons/yio/package.json", "yio/main.json", "yio_resources/active.json"):
                assert apk.namelist().count("assets/" + name) == 1, name
        adb = sdk / "platform-tools" / ("adb.exe" if WINDOWS else "adb")
        run([adb, "wait-for-device"], game)
        run([adb, "install", "-r", output], game)
        run([adb, "shell", "am", "start", "-W", "-a", "android.intent.action.MAIN",
             "-c", "android.intent.category.LAUNCHER", "-p", "org.yio.notebook"], game)
        for _ in range(60):
            pid = subprocess.run([adb, "shell", "pidof", "org.yio.notebook"],
                                 capture_output=True, text=True, check=False, timeout=10).stdout.strip()
            log = run([adb, "logcat", "-d", "--pid", pid], game) if pid else ""
            if marker in log:
                break
            time.sleep(1)
        if marker not in log:
            raise RuntimeError(run([adb, "logcat", "-d", "-t", "500"], game)[-8000:])
        evidence = [line for line in log.splitlines() if any(word in line for word in
                    ("Godot Engine", "Initialize godot-rust", marker))]
        (args.out / "launch.log").write_text("\n".join(evidence) + "\n", encoding="utf-8")
        report["deviceAbi"] = run([adb, "shell", "getprop", "ro.product.cpu.abi"], game).strip()
        report["deviceApi"] = run([adb, "shell", "getprop", "ro.build.version.sdk"], game).strip()
    else:
        launch_log = args.out / "launch.log"
        launch_log.unlink(missing_ok=True)
        log = run_godot([output, "--headless", "--log-file", launch_log, "--quit-after", "240"], game.parent)
        assert marker in log.splitlines(), log
        report["pckSha256"] = digest(output.with_suffix(".pck"))
        kit, = (game / ".yio/kits").iterdir()
        check_retirement(kit / EXE, args.godot, args.out)
    report.update(platform=platform.platform(), product=output.name, productSha256=digest(output), launch=marker)
    (args.out / "result.json").write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(report, indent=2))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("target", choices=("desktop", "android"))
    for name in ("archive", "godot", "templates", "out"):
        parser.add_argument(name, type=lambda p: Path(p).resolve())
    parser.add_argument("--previous", type=lambda p: Path(p).resolve())
    parser.add_argument("--browser")
    args = parser.parse_args()
    args.out.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="yio-standard-") as scratch:
        game = Path(scratch) / "Existing game"
        game.mkdir()
        accept(args, game)
