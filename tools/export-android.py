"""Build and verify a signed APK from a Yio Godot .NET example."""

import argparse
import ctypes
import hashlib
import json
import os
import platform
import shutil
import struct
import sys
import subprocess
import tempfile
from pathlib import Path
from xml.etree import ElementTree
from zipfile import ZipFile

ROOT = Path(__file__).resolve().parents[1]
ABIS = {
    "arm64-v8a": ("aarch64-linux-android", 183),
    "x86_64": ("x86_64-linux-android", 62),
}
NATIVE = ("libyio_godot.so", "libyio_ffi_c.so")


def run(command, cwd, env):
    subprocess.run([str(x) for x in command], cwd=cwd, env=env, check=True)


def build_native(sdk, abis, destination, cache, managed=True):
    ndk = sdk / "ndk/29.0.14206865/toolchains/llvm/prebuilt"
    host = {"Windows": "windows-x86_64", "Linux": "linux-x86_64"}[platform.system()]
    for abi in abis:
        target = ABIS[abi][0]
        clang = ndk / host / "bin" / (target + "24-clang" + (".cmd" if os.name == "nt" else ""))
        if not clang.is_file():
            raise FileNotFoundError(clang)
        env = os.environ.copy()
        env[f"CARGO_TARGET_{target.upper().replace('-', '_')}_LINKER"] = str(clang)
        packages = ["-p", "yio-godot"]
        if managed:
            packages.extend(["-p", "yio_ffi_c"])
        run(["cargo", "build", "--locked", "--release", "--target", target,
             "--target-dir", cache, *packages], ROOT, env)
        (destination / abi).mkdir(parents=True, exist_ok=True)
        for name in NATIVE if managed else NATIVE[:1]:
            shutil.copy2(cache / target / "release" / name, destination / abi / name)


def debug_keystore(cache, java, env):
    cache.mkdir(parents=True, exist_ok=True)
    key = cache / "debug.keystore"
    if not key.is_file():
        run([java / "bin/keytool", "-genkeypair", "-keyalg", "RSA", "-alias", "androiddebugkey",
             "-keystore", key, "-storepass", "android", "-keypass", "android",
             "-dname", "CN=Android Debug,O=Android,C=US", "-validity", "9999"], cache, env)
    return key


def settings(scratch, sdk, java, key, version, env):
    config = scratch / "config"
    if os.name == "nt":
        env["APPDATA"] = str(config)
        folder = config / "Godot"
    else:
        env["XDG_CONFIG_HOME"] = str(config)
        env["XDG_DATA_HOME"] = str(scratch / "data")
        env["XDG_CACHE_HOME"] = str(scratch / "cache")
        folder = config / "godot"
    folder.mkdir(parents=True)
    major_minor = ".".join(version.split(".")[:2])
    (folder / f"editor_settings-{major_minor}.tres").write_text(
        '[gd_resource type="EditorSettings" format=3]\n\n[resource]\n'
        'export/android/shutdown_adb_on_exit = false\n'
        + "".join(f"export/android/{name} = {json.dumps(path.as_posix(), ensure_ascii=False)}\n"
                  for name, path in (("java_sdk_path", java), ("android_sdk_path", sdk), ("debug_keystore", key))),
        encoding="utf-8")


def verify_native(entry, abi):
    header = entry.read(64)
    if header[:6] != b"\x7fELF\x02\x01" or struct.unpack_from("<H", header, 18)[0] != ABIS[abi][1]:
        raise ValueError(f"Wrong ELF architecture: {entry.name}")
    offset = struct.unpack_from("<Q", header, 32)[0]
    size, count = struct.unpack_from("<HH", header, 54)
    entry.seek(offset)
    loads = []
    for _ in range(count):
        segment = entry.read(size)
        if struct.unpack_from("<I", segment)[0] == 1:
            loads.append(struct.unpack_from("<Q", segment, 48)[0])
    if not loads or min(loads) < 16384:
        raise ValueError(f"ELF load segments require 16 KiB alignment: {entry.name}")


def verify(apk, java, sdk, abis, expected_format, env):
    signer = sdk / "build-tools/36.1.0/lib/apksigner.jar"
    run([java / "bin/java", "-jar", signer, "verify", "--verbose", apk], apk.parent, env)
    run([signer.parents[1] / "zipalign", "-c", "-P", "16", "4", apk], apk.parent, env)
    with ZipFile(apk) as archive:
        names = archive.namelist()
        actual = {path.split("/")[1] for path in names if path.startswith("lib/") and path.endswith(".so")}
        if actual != set(abis):
            raise ValueError(f"Expected APK ABIs {abis}, got {sorted(actual)}")
        for abi in abis:
            for library in (*NATIVE, "libgodot_android.so"):
                path = f"lib/{abi}/{library}"
                if names.count(path) != 1:
                    raise ValueError(f"Expected exactly one {path}")
            for path in names:
                if path.startswith(f"lib/{abi}/") and path.endswith(".so"):
                    with archive.open(path) as entry:
                        verify_native(entry, abi)
            arch = "arm64" if abi == "arm64-v8a" else "x86_64"
            if f"assets/.godot/mono/publish/{arch}/.dotnet-publish-manifest" not in names:
                raise ValueError(f"APK is missing the managed publish output for {abi}")
        active = json.loads(archive.read("assets/yio_resources/active.json"))
        generation = "assets/yio_resources/" + active["root"] + "/"
        manifest = json.loads(archive.read(generation + "yio.runtime.json"))
        for package in manifest["packages"]:
            with archive.open(generation + f"ui/{package}.pkg.bin") as entry:
                if entry.read(8) != struct.pack("<4sI", b"YPKG", expected_format):
                    raise ValueError(f"Package {package} does not match native format {expected_format}")


def export(args):
    source, sdk, java = args.project, args.sdk, args.java
    version = (ROOT / ".godot-version").read_text().strip()
    if not (source / "project.godot").is_file():
        raise FileNotFoundError(source / "project.godot")
    if args.output.suffix.lower() != ".apk":
        raise ValueError("Output must end in .apk")
    if not 1 <= args.version_code <= 2_100_000_000:
        raise ValueError("Android version code must be between 1 and 2100000000")
    if not sdk or not java:
        raise ValueError("Set ANDROID_HOME and JAVA_HOME or pass --sdk and --java")
    abis = args.abi or ["arm64-v8a"]
    cache = ROOT / "target/android-build"
    cache.mkdir(parents=True, exist_ok=True)
    args.output.parent.mkdir(parents=True, exist_ok=True)
    env = {**os.environ, "JAVA_HOME": str(java), "ANDROID_HOME": str(sdk)}
    env.setdefault("GRADLE_USER_HOME", str(cache / "gradle"))
    kit = cache / "kit"
    run(["pwsh", "-NoProfile", "-File", ROOT / "tools/package-dev.ps1",
         "-OutputDirectory", kit, "-Profile", "debug"], ROOT, env)
    desktop_ffi = kit / ("yio_ffi_c.dll" if os.name == "nt" else "libyio_ffi_c.so")
    expected_format = ctypes.CDLL(str(desktop_ffi)).yio_pkg_format_version()
    key = cache / "debug.keystore" if args.release else debug_keystore(cache, java, env)
    mode = "release" if args.release else "debug"
    template = args.templates / "android_source.zip"
    if not template.is_file():
        raise FileNotFoundError(template)
    with tempfile.TemporaryDirectory(prefix="yio-android-", dir=args.output.parent) as tmp:
        scratch = Path(tmp)
        game = scratch / "game"
        shutil.copytree(source, game, ignore=shutil.ignore_patterns(".git", ".godot"))
        settings(scratch, sdk, java, key, version, env)
        cli = kit / ("yio.exe" if os.name == "nt" else "yio")
        for command in [("init", "--dotnet"), ("check",), ("build",)]:
            run([cli, "--root", game, *command], game, env)
        build_native(sdk, abis, game / "addons/yio/bin/android", cache)
        feed = args.godot.parent / "GodotSharp/Tools/nupkgs"
        config = ElementTree.Element("configuration")
        sources = ElementTree.SubElement(config, "packageSources")
        ElementTree.SubElement(sources, "clear")
        ElementTree.SubElement(sources, "add", key="Godot", value=str(feed))
        ElementTree.SubElement(sources, "add", key="nuget.org", value="https://api.nuget.org/v3/index.json")
        ElementTree.ElementTree(config).write(game / "NuGet.Config", encoding="utf-8")
        run(["dotnet", "build", "--nologo", "-v:q", next(game.glob("*.sln"))], game, env)
        (game / "export_presets.cfg").write_text(
            '[preset.0]\nname="Android"\nplatform="Android"\nrunnable=true\nexport_filter="all_resources"\n'
            'include_filter=""\nexclude_filter=""\n'
            '[preset.0.options]\n'
            + f'gradle_build/android_source_template={json.dumps(template.as_posix(), ensure_ascii=False)}\n'
            + 'gradle_build/use_gradle_build=true\npackage/signed=true\n'
            + 'package/unique_name="org.yio.museum"\n'
            + f'version/code={args.version_code}\n'
            + "".join(f"architectures/{name}={str(name in abis).lower()}\n"
                      for name in ("armeabi-v7a", "arm64-v8a", "x86", "x86_64")),
            encoding="utf-8")
        # The Windows console wrapper keeps waiting while Gradle daemons inherit its pipe.
        editor = args.godot
        if os.name == "nt" and editor.name.endswith("_console.exe"):
            editor = editor.with_name(editor.name.removesuffix("_console.exe") + ".exe")
        godot = [editor, "--headless", "--path", game]
        run([*godot, "--import", "--frame-delay", "1000"], game, env)
        apk = scratch / "game.apk"
        log = args.output.with_suffix(".export.log")
        run([*godot, "--log-file", log, "--install-android-build-template", "--export-" + mode, "Android", apk], game, env)
        # Godot 4.7.2 can query this setting after destroying EditorSettings on headless exit.
        teardown = 'ERROR: EditorSettings not instantiated yet when getting setting "export/android/shutdown_adb_on_exit".'
        if any("ERROR:" in line and line.strip() != teardown for line in log.read_text(encoding="utf-8").splitlines()):
            raise RuntimeError(f"Godot reported export errors in {log}")
        verify(apk, java, sdk, abis, expected_format, env)
        apk.replace(args.output)
    with args.output.open("rb") as result:
        print(f"{hashlib.file_digest(result, 'sha256').hexdigest()}  {args.output}")


def absolute(value):
    return Path(value).resolve()


if __name__ == "__main__" and "--native-libraries" in sys.argv[1:]:
    parser = argparse.ArgumentParser(description="Build both standard Android libraries for the development kit.")
    parser.add_argument("--native-libraries", required=True, type=absolute)
    parser.add_argument("--sdk", type=absolute, default=os.environ.get("ANDROID_HOME"))
    args = parser.parse_args()
    if not args.sdk:
        parser.error("Pass --sdk or set ANDROID_HOME")
    build_native(args.sdk, ABIS, args.native_libraries, ROOT / "target/android-build", managed=False)
elif __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("project", type=absolute)
    parser.add_argument("output", type=absolute)
    parser.add_argument("--godot", required=True, type=absolute)
    parser.add_argument("--templates", required=True, type=absolute)
    parser.add_argument("--sdk", default=os.getenv("ANDROID_HOME"), type=absolute)
    parser.add_argument("--java", default=os.getenv("JAVA_HOME"), type=absolute)
    parser.add_argument("--abi", choices=ABIS, action="append")
    parser.add_argument("--version-code", type=int, default=1, help="Android versionCode for installation upgrades.")
    parser.add_argument("--release", action="store_true", help="Use the Godot release signing environment variables.")
    export(parser.parse_args())
