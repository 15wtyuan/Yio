"""Build and verify a signed APK from a Yio Godot (.NET or standard) example."""

import argparse
import ctypes
import hashlib
import importlib.util
import json
import os
import platform
import re
import shutil
import struct
import subprocess
import sys
import tempfile
from pathlib import Path
from xml.etree import ElementTree
from zipfile import ZipFile

ROOT = Path(__file__).resolve().parents[1]
ABIS = {
    "arm64-v8a": ("aarch64-linux-android", 183),
    "x86_64": ("x86_64-linux-android", 62),
}
NATIVE = ("libyio_godot.so",)
TEARDOWN_ERROR = 'ERROR: EditorSettings not instantiated yet when getting setting "export/android/shutdown_adb_on_exit".'


def run(command, cwd, env):
    return subprocess.run(
        [str(x) for x in command],
        cwd=cwd,
        env=env,
        check=True,
        capture_output=True,
        text=True,
        encoding="utf-8",
        errors="replace",
    )


def sha256_file(path):
    with Path(path).open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def load_godot_runner():
    spec = importlib.util.spec_from_file_location("yio_godot_capture", ROOT / "tests/consumer/godot_capture.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module.run_godot


def build_native(sdk, abis, destination, cache):
    ndk = sdk / "ndk/29.0.14206865/toolchains/llvm/prebuilt"
    host = {"Windows": "windows-x86_64", "Linux": "linux-x86_64"}[platform.system()]
    for abi in abis:
        target = ABIS[abi][0]
        clang = ndk / host / "bin" / (target + "24-clang" + (".cmd" if os.name == "nt" else ""))
        if not clang.is_file():
            raise FileNotFoundError(clang)
        env = os.environ.copy()
        env[f"CARGO_TARGET_{target.upper().replace('-', '_')}_LINKER"] = str(clang)
        subprocess.run(
            ["cargo", "build", "--locked", "--release", "--target", target, "--target-dir", str(cache), "-p", "yio-godot"],
            cwd=ROOT,
            env=env,
            check=True,
        )
        (destination / abi).mkdir(parents=True, exist_ok=True)
        for name in NATIVE:
            shutil.copy2(cache / target / "release" / name, destination / abi / name)


def build_standard_kit(destination, cache, profile="release"):
    destination.mkdir(parents=True, exist_ok=True)
    cmd = ["cargo", "build", "--locked", "-p", "yio", "-p", "yio-godot", "--target-dir", str(cache)]
    if profile == "release":
        cmd.append("--release")
    subprocess.run(cmd, cwd=ROOT, check=True)
    out = cache / profile
    cli = out / ("yio.exe" if os.name == "nt" else "yio")
    lib = out / ("yio_godot.dll" if os.name == "nt" else "libyio_godot.so")
    for path in (
        cli,
        lib,
        ROOT / "crates/cli/templates/使用说明.md",
        ROOT / "docs/design/fence.md",
        ROOT / "tools/browser-report.py",
        ROOT / "LICENSE",
    ):
        shutil.copy2(path, destination / path.name)
    return destination


def debug_keystore(cache, java, env):
    cache.mkdir(parents=True, exist_ok=True)
    key = cache / "debug.keystore"
    if not key.is_file():
        run(
            [
                java / "bin/keytool",
                "-genkeypair",
                "-keyalg",
                "RSA",
                "-alias",
                "androiddebugkey",
                "-keystore",
                key,
                "-storepass",
                "android",
                "-keypass",
                "android",
                "-dname",
                "CN=Android Debug,O=Android,C=US",
                "-validity",
                "9999",
            ],
            cache,
            env,
        )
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
        + "".join(
            f"export/android/{name} = {json.dumps(path.as_posix(), ensure_ascii=False)}\n"
            for name, path in (("java_sdk_path", java), ("android_sdk_path", sdk), ("debug_keystore", key))
        ),
        encoding="utf-8",
    )


def find_build_tools(sdk):
    root = sdk / "build-tools"
    if not root.is_dir():
        raise FileNotFoundError(root)
    candidates = []
    for entry in root.iterdir():
        signer = entry / "lib/apksigner.jar"
        zipalign = entry / ("zipalign.exe" if os.name == "nt" else "zipalign")
        if signer.is_file() and zipalign.is_file():
            key = tuple(int(part) if part.isdigit() else 0 for part in re.split(r"[.\-]", entry.name))
            candidates.append((key, entry, signer, zipalign))
    if not candidates:
        raise FileNotFoundError(f"No Android build-tools with apksigner and zipalign under {root}")
    candidates.sort(reverse=True)
    _, folder, signer, zipalign = candidates[0]
    return folder, signer, zipalign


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
    return min(loads)


def parse_apksigner(output, java=None, apk=None, env=None):
    schemes = [
        f"v{n}"
        for n in ("1", "2", "3", "3.1", "4")
        if re.search(rf"Verified using v{re.escape(n)} scheme[^\n]*:\s*true", output)
    ]
    subjects = [s.strip() for s in re.findall(r"Signer #\d+ certificate DN:\s*(.+)", output)]
    certs = [m.lower() for m in re.findall(r"Signer #\d+ certificate SHA-256 digest:\s*([0-9a-fA-F]+)", output)]
    if (not subjects or not certs) and java and apk:
        cert_info = run([java / "bin/keytool", "-J-Duser.language=en", "-printcert", "-jarfile", apk], apk.parent, env).stdout
        if not subjects:
            subjects = [s.strip() for s in re.findall(r"^Owner:\s*(.+)$", cert_info, re.MULTILINE)]
        if not certs:
            certs = [
                m.replace(":", "").lower()
                for m in re.findall(r"^\s*SHA256:\s*([0-9A-Fa-f:]+)$", cert_info, re.MULTILINE)
            ]
    return {
        "signatureSchemes": schemes,
        "subjects": subjects,
        "certificateSha256": certs,
    }


def read_pkg_format_version():
    source = (ROOT / "crates/runtime/src/asset/mod.rs").read_text(encoding="utf-8")
    match = re.search(r"pub const PKG_FORMAT_VERSION:\s*u32\s*=\s*(\d+);", source)
    if not match:
        raise ValueError("Could not locate PKG_FORMAT_VERSION in crates/runtime/src/asset/mod.rs")
    return int(match.group(1))


def verify(apk, java, sdk, abis, expected_format, env, managed=True, expected_page_format=None):
    build_tools, signer, zipalign = find_build_tools(sdk)
    signed = run([java / "bin/java", "-jar", signer, "verify", "--verbose", "--print-certs", apk], apk.parent, env)
    run([zipalign, "-c", "-P", "16", "4", apk], apk.parent, env)
    abi_report = {}
    packages_report = {}
    addon_meta = None
    with ZipFile(apk) as archive:
        names = archive.namelist()
        actual = {path.split("/")[1] for path in names if path.startswith("lib/") and path.endswith(".so")}
        if actual != set(abis):
            raise ValueError(f"Expected APK ABIs {abis}, got {sorted(actual)}")
        if not managed:
            mono = [
                name
                for name in names
                if "/mono/" in name
                or name.startswith("assets/addons/yio/dotnet/")
                or "libmonosgen" in name
                or name.endswith((".dll", "libyio_ffi_c.so", ".dotnet-publish-manifest"))
            ]
            if mono:
                raise ValueError(f"Standard Godot APK unexpectedly contains managed artifacts: {mono[:5]}")
            addon_meta = json.loads(archive.read("assets/addons/yio/package.json"))
            if addon_meta.get("dotnet") is not False:
                raise ValueError(f"Expected standard addon metadata with dotnet=false, got {addon_meta}")
            if expected_page_format is not None and addon_meta.get("page_format") != expected_page_format:
                raise ValueError(f"Addon page_format {addon_meta.get('page_format')} != {expected_page_format}")
        expected_libs = (*NATIVE, "libgodot_android.so")
        for abi in abis:
            for library in expected_libs:
                path = f"lib/{abi}/{library}"
                if names.count(path) != 1:
                    raise ValueError(f"Expected exactly one {path}")
            so_files = [path for path in names if path.startswith(f"lib/{abi}/") and path.endswith(".so")]
            min_align = None
            for path in so_files:
                with archive.open(path) as entry:
                    align = verify_native(entry, abi)
                    min_align = align if min_align is None else min(min_align, align)
            yio_hashes = {
                lib: hashlib.sha256(archive.read(f"lib/{abi}/{lib}")).hexdigest()
                for lib in NATIVE
            }
            abi_report[abi] = {
                "nativeLibraries": len(so_files),
                "minimumLoadAlignmentBytes": min_align,
                "yioSha256": yio_hashes,
            }
            if managed:
                arch = "arm64" if abi == "arm64-v8a" else "x86_64"
                if f"assets/.godot/mono/publish/{arch}/.dotnet-publish-manifest" not in names:
                    raise ValueError(f"APK is missing the managed publish output for {abi}")
        active = json.loads(archive.read("assets/yio_resources/active.json"))
        generation = "assets/yio_resources/" + active["root"] + "/"
        manifest = json.loads(archive.read(generation + "yio.runtime.json"))
        for face in manifest.get("fonts", []):
            font_entry = generation + "fonts/" + face["file"]
            if archive.getinfo(font_entry).file_size <= 0:
                raise ValueError(f"Empty font in APK: {font_entry}")
        for package in manifest["packages"]:
            data = archive.read(generation + f"ui/{package}.pkg.bin")
            if data[:8] != struct.pack("<4sI", b"YPKG", expected_format):
                raise ValueError(f"Package {package} does not match native format {expected_format}")
            packages_report[package] = hashlib.sha256(data).hexdigest()
    return {
        "buildTools": build_tools.name,
        "signing": parse_apksigner(signed.stdout + "\n" + signed.stderr, java=java, apk=apk, env=env),
        "zipAlignmentBytes": 16384,
        "abis": abi_report,
        "uiPackageSha256": packages_report,
        "addon": addon_meta,
    }


def read_project_version(project_godot):
    match = re.search(r'^config/version="([^"]+)"', project_godot.read_text(encoding="utf-8"), re.MULTILINE)
    return match.group(1) if match else "0.2.1"


def export_standard(args):
    source, sdk, java = args.project, args.sdk, args.java
    pinned = (ROOT / ".godot-version").read_text(encoding="utf-8").strip()
    if not (source / "project.godot").is_file():
        raise FileNotFoundError(source / "project.godot")
    if args.output.suffix.lower() != ".apk":
        raise ValueError("Output must end in .apk")
    if not 1 <= args.version_code <= 2_100_000_000:
        raise ValueError("Android version code must be between 1 and 2100000000")
    if not sdk or not java:
        raise ValueError("Set ANDROID_HOME and JAVA_HOME or pass --sdk and --java")
    run_godot = load_godot_runner()
    abis = args.abi or ["arm64-v8a", "x86_64"]
    cache = ROOT / "target/android-build"
    cache.mkdir(parents=True, exist_ok=True)
    args.output.parent.mkdir(parents=True, exist_ok=True)
    env = {**os.environ, "JAVA_HOME": str(java), "ANDROID_HOME": str(sdk)}
    kit = args.kit if args.kit else build_standard_kit(cache / "kit-standard", cache, profile="release")
    cli = kit / ("yio.exe" if os.name == "nt" else "yio")
    cli_info = json.loads(run([cli, "--json", "version"], ROOT, env).stdout)
    expected_page_format = cli_info["page_format"]
    expected_pkg_format = read_pkg_format_version()
    kit_godot = kit / ("yio_godot.dll" if os.name == "nt" else "libyio_godot.so")
    if kit_godot.is_file():
        kit_lib = ctypes.CDLL(str(kit_godot))
        pkg_version_fn = getattr(kit_lib, "yio_pkg_format_version", None)
        if pkg_version_fn is not None:
            kit_pkg_format = pkg_version_fn()
            if kit_pkg_format != expected_pkg_format:
                raise ValueError(
                    f"Kit package format {kit_pkg_format} differs from source {expected_pkg_format}; rebuild or pass matching --kit"
                )
    mode = "release" if args.release else "debug"
    template_name = "android_release.apk" if args.release else "android_debug.apk"
    template = args.templates / template_name
    if not template.is_file():
        raise FileNotFoundError(template)
    debug_key = debug_keystore(cache, java, env)
    release_key = os.environ.get("GODOT_ANDROID_KEYSTORE_RELEASE_PATH")
    release_user = os.environ.get("GODOT_ANDROID_KEYSTORE_RELEASE_USER")
    release_password = os.environ.get("GODOT_ANDROID_KEYSTORE_RELEASE_PASSWORD")
    signing_purpose = "release key" if release_key else "local acceptance key"
    if args.release and release_key and (not release_user or not release_password):
        raise ValueError(
            "Set GODOT_ANDROID_KEYSTORE_RELEASE_USER and GODOT_ANDROID_KEYSTORE_RELEASE_PASSWORD alongside GODOT_ANDROID_KEYSTORE_RELEASE_PATH"
        )
    if args.release and not release_key:
        release_key = str(debug_key)
        release_user = "androiddebugkey"
        release_password = "android"
    version_name = read_project_version(source / "project.godot")
    with tempfile.TemporaryDirectory(prefix="yio-standard-android-", dir=args.output.parent) as tmp:
        scratch = Path(tmp)
        game = scratch / "game"
        if (source / "install.py").is_file():
            run([sys.executable, source / "install.py", kit, game], scratch, env)
        else:
            shutil.copytree(source, game, ignore=shutil.ignore_patterns(".git", ".godot"))
            for command in ("init", "check", "build"):
                run([cli, "--root", game, command], game, env)
        if args.orientation is not None:
            orient_code = {"landscape": 0, "portrait": 1, "sensor-landscape": 4, "sensor": 6}[args.orientation]
            project_file = game / "project.godot"
            text = project_file.read_text(encoding="utf-8")
            if re.search(r"^window/handheld/orientation=", text, re.MULTILINE):
                text = re.sub(r"^window/handheld/orientation=\d+", f"window/handheld/orientation={orient_code}", text, flags=re.MULTILINE)
            else:
                text = text.replace("[display]\n", f"[display]\nwindow/handheld/orientation={orient_code}\n", 1)
            project_file.write_text(text, encoding="utf-8")
        settings(scratch, sdk, java, debug_key, pinned, env)
        android_libs = game / "addons/yio/bin/android"
        missing_abis = []
        for abi in abis:
            dest = android_libs / abi / NATIVE[0]
            if args.libraries:
                src = args.libraries / abi / NATIVE[0]
                if not src.is_file():
                    raise FileNotFoundError(src)
                dest.parent.mkdir(parents=True, exist_ok=True)
                shutil.copy2(src, dest)
            elif not dest.is_file():
                kit_lib = kit / "android" / abi / NATIVE[0]
                if kit_lib.is_file():
                    dest.parent.mkdir(parents=True, exist_ok=True)
                    shutil.copy2(kit_lib, dest)
                else:
                    missing_abis.append(abi)
        if missing_abis:
            build_native(args.ndk_sdk or sdk, missing_abis, android_libs, cache)
        include_filter = (
            args.include_filter
            if args.include_filter is not None
            else ("diagnostic-codes.json" if (game / "diagnostic-codes.json").is_file() else "")
        )
        preset_lines = [
            '[preset.0]',
            'name="Android"',
            'platform="Android"',
            'runnable=true',
            'export_filter="all_resources"',
            f'include_filter={json.dumps(include_filter, ensure_ascii=False)}',
            'exclude_filter=""',
            '[preset.0.options]',
            f'custom_template/{mode}={json.dumps(template.as_posix(), ensure_ascii=False)}',
            'gradle_build/use_gradle_build=false',
            'package/signed=true',
            f'package/unique_name={json.dumps(args.package, ensure_ascii=False)}',
            f'version/code={args.version_code}',
            f'version/name={json.dumps(version_name, ensure_ascii=False)}',
        ]
        if args.release:
            preset_lines.extend([
                f'keystore/release={json.dumps(Path(release_key).as_posix(), ensure_ascii=False)}',
                f'keystore/release_user={json.dumps(release_user, ensure_ascii=False)}',
                f'keystore/release_password={json.dumps(release_password, ensure_ascii=False)}',
            ])
        preset_lines.extend(
            f"architectures/{name}={str(name in abis).lower()}"
            for name in ("armeabi-v7a", "arm64-v8a", "x86", "x86_64")
        )
        (game / "export_presets.cfg").write_text("\n".join(preset_lines) + "\n", encoding="utf-8")
        godot = [args.godot, "--headless", "--path", game]
        import_log = run_godot([*godot, "--import", "--frame-delay", "1000"], game, env=env)
        banner = re.search(r"^Godot Engine v(\S+)", import_log, re.MULTILINE)
        engine_version = banner[1] if banner else ""
        if not engine_version.startswith(pinned + ".") or "mono" in engine_version:
            raise ValueError(f"Expected standard Godot {pinned}, got {engine_version or import_log[:200]}")
        apk = scratch / "game.apk"
        log = args.output.with_suffix(".export.log")
        run_godot([*godot, "--log-file", log, "--export-" + mode, "Android", apk], game, env=env)
        if any("ERROR:" in line and line.strip() != TEARDOWN_ERROR for line in log.read_text(encoding="utf-8").splitlines()):
            raise RuntimeError(f"Godot reported export errors in {log}")
        checked = verify(
            apk, java, sdk, abis, expected_pkg_format, env,
            managed=False, expected_page_format=expected_page_format,
        )
        apk.replace(args.output)
    apk_sha = sha256_file(args.output)
    commit = run(["git", "-c", f"safe.directory={ROOT.as_posix()}", "rev-parse", "HEAD"], ROOT, env).stdout.strip()
    manifest = {
        "sourceCommit": commit,
        "godot": engine_version,
        "cliVersion": cli_info["cli"],
        "pageFormat": expected_page_format,
        "packageFormat": expected_pkg_format,
        "addon": checked["addon"],
        "template": template_name,
        "templateSha256": sha256_file(template),
        "artifact": args.output.name,
        "sizeBytes": args.output.stat().st_size,
        "sha256": apk_sha,
        "package": {
            "name": args.package,
            "versionName": version_name,
            "versionCode": args.version_code,
            "debuggable": not args.release,
        },
        "buildTools": checked["buildTools"],
        "signing": {"purpose": signing_purpose, **checked["signing"]},
        "zipAlignmentBytes": checked["zipAlignmentBytes"],
        "abis": checked["abis"],
        "uiPackageSha256": checked["uiPackageSha256"],
    }
    manifest_path = args.manifest if args.manifest else args.output.with_suffix(".manifest.json")
    manifest_path.write_text(json.dumps(manifest, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(f"{apk_sha}  {args.output}")


def export(args):
    if args.standard:
        return export_standard(args)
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
    desktop_godot = kit / ("yio_godot.dll" if os.name == "nt" else "libyio_godot.so")
    expected_format = ctypes.CDLL(str(desktop_godot)).yio_pkg_format_version()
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
        build_native(args.ndk_sdk or sdk, abis, game / "addons/yio/bin/android", cache)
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
            + f'package/unique_name={json.dumps(args.package, ensure_ascii=False)}\n'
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
        if any("ERROR:" in line and line.strip() != TEARDOWN_ERROR for line in log.read_text(encoding="utf-8").splitlines()):
            raise RuntimeError(f"Godot reported export errors in {log}")
        verify(apk, java, sdk, abis, expected_format, env, managed=True)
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
    build_native(args.sdk, ABIS, args.native_libraries, ROOT / "target/android-build")
elif __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("project", type=absolute)
    parser.add_argument("output", type=absolute)
    parser.add_argument("--godot", required=True, type=absolute)
    parser.add_argument("--templates", required=True, type=absolute)
    parser.add_argument("--sdk", default=os.getenv("ANDROID_HOME"), type=absolute)
    parser.add_argument("--java", default=os.getenv("JAVA_HOME"), type=absolute)
    parser.add_argument("--ndk-sdk", type=absolute, help="Optional SDK root containing ndk/29.0.14206865 when separate from --sdk.")
    parser.add_argument("--abi", choices=ABIS, action="append")
    parser.add_argument("--version-code", type=int, default=1, help="Android versionCode for installation upgrades.")
    parser.add_argument("--package", default="org.yio.museum", help="Android package unique name.")
    parser.add_argument("--standard", action="store_true", help="Export a standard Godot (non-.NET) project with stock Android templates.")
    parser.add_argument("--kit", type=absolute, help="Prebuilt Yio kit directory for --standard export.")
    parser.add_argument("--libraries", type=absolute, help="Directory with <abi>/libyio_godot.so for --standard export.")
    parser.add_argument("--manifest", type=absolute, help="Path to write the JSON build manifest for --standard export.")
    parser.add_argument("--orientation", choices=("landscape", "portrait", "sensor-landscape", "sensor"), help="Override window/handheld/orientation in the exported copy.")
    parser.add_argument("--include-filter", help="Optional Godot export include_filter glob list for --standard export.")
    parser.add_argument("--release", action="store_true", help="Export a release APK (uses GODOT_ANDROID_KEYSTORE_RELEASE_* if set, else local acceptance keystore in --standard).")
    export(parser.parse_args())
