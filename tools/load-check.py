"""Load the default first screen, a one-line rounded variant and every catalog specimen
in a standard Godot 4.7.2 game installed outside the repository.

The command does what tools/test-consumer.ps1 does without PowerShell 7: build the
development package from --source, install it into a fresh game with the default
`yio init`, then let real Godot processes load pages through tests/consumer/load_probe.gd.
report.json and summary.md land in --out. The verdict is decided by summarize() in a
fixed order: every required command must exit 0, then the pages must load, then the
rounded swatch must be drawn rounded in the game and in the browser. Exit code 0 means
all of that held, 1 that the check finished and something did not, 2 that the check
itself could not finish."""

import argparse
import csv
import difflib
import hashlib
import json
import os
import platform
import re
import shutil
import string
import subprocess
import sys
import tempfile
import time
import traceback
from collections import Counter
from datetime import datetime, timezone
from pathlib import Path

REPO = Path(__file__).resolve().parents[1]
PROBE = REPO / "tests/consumer/load_probe.gd"
SPECIMENS = "tools/catalog/specimens.tsv"
MUSEUM_UI = "examples/museum/ui"
RADIUS = "border-radius: 8px"
STAGE_SCENE = "res://addons/yio/stage.tscn"
FIRST_SCREEN = {"ids": ["page", "title", "swatch"], "size": [760, 400]}
# Offsets inside an element's rectangle; "center" picks its middle on that axis.
SAMPLES = {"swatch.center": ["center", "center"], "swatch.corner": [1.5, 1.5], "swatch.edge": ["center", 1.5]}
FAMILIES = dict(zip("SLPTIACHE", ("结构", "布局", "绘图", "文字", "控件", "动画", "组件", "宿主", "工程")))
PROJECT = 'config_version=5\n\n[application]\n\nconfig/name="Yio Load Check"\nrun/main_scene="res://main.tscn"\n'
MAIN_SCENE = '[gd_scene format=3]\n\n[node name="Main" type="Node2D"]\n'
PAGE_STATUS = {"loaded": "加载成功", "host_error": "宿主加载错误", "missing_file": "缺文件",
               "infrastructure": "基础设施失败"}
LAUNCHES = {"default_scene": "按使用说明直接启动首屏场景", "load_page": "新建舞台后调用 load_page"}
GROUPS = {"first_screen": "首屏", "rounded": "圆角", "specimens": "标本"}
APPEARANCE = {"captured": "已截图", "skipped": "未截图（页面未加载）", "not requested": "未截图", "failed": "截图失败"}
CAPTURE_MODE = {"private desktop": "有窗口的 Godot 跑在一块独立的桌面上，不会出现在当前屏幕，也拿不到焦点",
                "window": "直接开窗口（仅在无人的显示环境下使用，例如 xvfb）", "not requested": "未截图（没有加 --capture）"}
# A host's reason text, a stable key and what it means for a reader.
HOST_CAUSES = [
    ("missing field `elements`", "host_reads_only_legacy_json",
     "页面被编成新版二进制包，标准宿主只认旧版 JSON 页面包，把新版入口当旧版解析时缺 elements"),
    ("unsupported Yio page format", "unsupported_page_format", "宿主不认识该页面包格式"),
    ("could not load res://addons/yio/yio.gdextension", "extension_not_loaded", "原生扩展没有加载"),
    ("Yio runtime version mismatch", "host_version_mismatch", "插件与命令行版本不一致"),
    ("missing or invalid res://yio_resources/active.json", "resources_missing", "资源代缺失或无效"),
    ("invalid runtime manifest", "runtime_manifest_invalid", "资源代里的运行清单无效"),
    ("template missing from active generation", "template_missing", "页面不在当前生效的资源代里"),
    ("invalid atlas", "atlas_invalid", "图集清单无效"),
    ("page needs one root div", "page_rejected_by_host", "宿主拒绝页面结构"),
    ("invalid parent for element", "page_rejected_by_host", "宿主拒绝页面结构"),
    ("duplicate id", "page_rejected_by_host", "宿主拒绝页面结构"),
    ("place text inside", "page_rejected_by_host", "宿主拒绝页面结构"),
    ("invalid value for", "page_rejected_by_host", "宿主拒绝页面结构"),
    ("File not found", "entry_unreadable", "宿主打不开页面包入口"),
    ("expected a sibling .pkg.bin", "binary_missing", "页面包入口指向的二进制包不存在"),
    ("invalid package or template", "descriptor_invalid", "页面包入口里的包名或模板名无效"),
    ("missing YioRuntime in", "runtime_class_missing", "插件里没有新版运行时，宿主与开发包不配套"),
]
# Findings of the check itself rather than words from the host.
CHECK_CAUSES = {
    "build_failed": "构建失败，没有产出页面包",
    "not_in_catalog": "工作区里没有登记这个页面",
    "entry_not_written": "构建通过但没有写出这个页面的入口",
    "godot_timeout": "Godot 进程超时",
    "godot_start_failed": "Godot 进程无法启动",
    "godot_crashed": "Godot 进程异常退出，没有给出结果",
    "probe_failed": "探针没有给出加载结论",
}
CAUSE_LABELS = {key: label for _, key, label in HOST_CAUSES} | CHECK_CAUSES | {
    "other_host_error": "其他宿主错误"}


class Failure(Exception):
    """The check itself cannot continue."""


if os.name == "nt":
    import ctypes
    from ctypes import wintypes

    class StartupInfo(ctypes.Structure):
        _fields_ = [("cb", wintypes.DWORD), ("lpReserved", wintypes.LPWSTR), ("lpDesktop", wintypes.LPWSTR),
                    ("lpTitle", wintypes.LPWSTR), ("dwX", wintypes.DWORD), ("dwY", wintypes.DWORD),
                    ("dwXSize", wintypes.DWORD), ("dwYSize", wintypes.DWORD), ("dwXCountChars", wintypes.DWORD),
                    ("dwYCountChars", wintypes.DWORD), ("dwFillAttribute", wintypes.DWORD), ("dwFlags", wintypes.DWORD),
                    ("wShowWindow", wintypes.WORD), ("cbReserved2", wintypes.WORD), ("lpReserved2", ctypes.c_void_p),
                    ("hStdInput", wintypes.HANDLE), ("hStdOutput", wintypes.HANDLE), ("hStdError", wintypes.HANDLE)]

    class ProcessInformation(ctypes.Structure):
        _fields_ = [("hProcess", wintypes.HANDLE), ("hThread", wintypes.HANDLE),
                    ("dwProcessId", wintypes.DWORD), ("dwThreadId", wintypes.DWORD)]

    user32, kernel32 = ctypes.WinDLL("user32", use_last_error=True), ctypes.WinDLL("kernel32", use_last_error=True)
    user32.CreateDesktopW.restype = wintypes.HANDLE
    user32.CreateDesktopW.argtypes = [wintypes.LPCWSTR, wintypes.LPCWSTR, ctypes.c_void_p, wintypes.DWORD, wintypes.DWORD, ctypes.c_void_p]
    user32.CloseDesktop.argtypes = [wintypes.HANDLE]
    kernel32.CreateProcessW.argtypes = [wintypes.LPCWSTR, wintypes.LPWSTR, ctypes.c_void_p, ctypes.c_void_p, wintypes.BOOL,
                                        wintypes.DWORD, ctypes.c_void_p, wintypes.LPCWSTR, ctypes.POINTER(StartupInfo),
                                        ctypes.POINTER(ProcessInformation)]
    kernel32.WaitForSingleObject.argtypes = [wintypes.HANDLE, wintypes.DWORD]
    kernel32.GetExitCodeProcess.argtypes = [wintypes.HANDLE, ctypes.POINTER(wintypes.DWORD)]
    kernel32.TerminateProcess.argtypes = [wintypes.HANDLE, wintypes.UINT]
    kernel32.CloseHandle.argtypes = [wintypes.HANDLE]

    class PrivateDesktop:
        """A desktop object of its own: whatever Godot draws there never shows on, or takes
        focus from, the desktop someone is working on."""

        def run(self, command, cwd, timeout):
            """Start a process here and wait for it; None when it had to be terminated."""
            name = f"YioLoadCheck.{os.getpid()}"
            desktop = user32.CreateDesktopW(name, None, None, 0, 0x000F01FF, None)
            if not desktop:
                raise OSError(ctypes.FormatError(ctypes.get_last_error()))
            try:
                startup = StartupInfo(cb=ctypes.sizeof(StartupInfo), lpDesktop=name)
                information = ProcessInformation()
                line = ctypes.create_unicode_buffer(subprocess.list2cmdline([str(part) for part in command]))
                if not kernel32.CreateProcessW(None, line, None, None, False, 0, None, str(cwd),
                                               ctypes.byref(startup), ctypes.byref(information)):
                    raise OSError(ctypes.FormatError(ctypes.get_last_error()))
                kernel32.CloseHandle(information.hThread)
                try:
                    waited = kernel32.WaitForSingleObject(information.hProcess, int(timeout * 1000))
                    if waited == 0x102:  # WAIT_TIMEOUT
                        kernel32.TerminateProcess(information.hProcess, 1)
                        kernel32.WaitForSingleObject(information.hProcess, 5000)
                        return None
                    if waited != 0:  # WAIT_FAILED
                        raise OSError(ctypes.FormatError(ctypes.get_last_error()))
                    code = wintypes.DWORD()
                    kernel32.GetExitCodeProcess(information.hProcess, ctypes.byref(code))
                    return code.value
                finally:
                    kernel32.CloseHandle(information.hProcess)
            finally:
                user32.CloseDesktop(desktop)


def windowed_executable(godot):
    """On a private desktop no console is reached, so start the engine itself rather than
    the _console.exe wrapper that only relays its output."""
    real = godot.with_name(godot.name.replace("_console.exe", ".exe"))
    return real if godot.name.endswith("_console.exe") and real.is_file() else godot


def sha256(path):
    value = hashlib.sha256()
    with open(path, "rb") as source:
        for block in iter(lambda: source.read(1 << 20), b""):
            value.update(block)
    return value.hexdigest()


def digest(hashes):
    """One digest for many named files; neither their order nor a generation name may matter."""
    return hashlib.sha256("".join(f"{name}\0{value}\n" for name, value in sorted(hashes.items())).encode()).hexdigest()


def command_output(*command):
    try:
        result = subprocess.run(command, capture_output=True, text=True, encoding="utf-8", errors="replace", timeout=120)
    except (OSError, subprocess.TimeoutExpired) as error:
        return f"unavailable: {error}"
    return result.stdout.strip()


def git(source, *arguments):
    result = subprocess.run(["git", "-C", str(source), *arguments], capture_output=True)
    if result.returncode:
        raise Failure(f"git {' '.join(arguments)} failed in {source}: {result.stderr.decode('utf-8', 'replace').strip()}")
    return result.stdout


def describe_source(source):
    """Name the commit and, when the tree is not clean, fingerprint exactly what was built."""
    status = git(source, "status", "--porcelain", "-z", "--untracked-files=all")
    changed = [entry[3:].decode("utf-8", "replace") for entry in status.split(b"\0") if entry]
    fingerprint = hashlib.sha256(status + git(source, "diff", "HEAD", "--binary"))
    for name in changed:
        if (source / name).is_file():
            fingerprint.update(name.encode() + b"\0" + (source / name).read_bytes())
    return {"commit": git(source, "rev-parse", "HEAD").decode().strip(),
            "branch": git(source, "rev-parse", "--abbrev-ref", "HEAD").decode().strip(),
            "dirty": bool(changed), "changed_files": changed, "state_sha256": fingerprint.hexdigest()}


def find_godot(source, explicit):
    if explicit:
        return Path(explicit)
    if os.environ.get("GODOT_BIN"):
        return Path(os.environ["GODOT_BIN"])
    version = (source / ".godot-version").read_text(encoding="utf-8").strip()
    # Where tools/install-godot.ps1 unpacks the official release. The folder is ignored by git,
    # so a worktree finds the engine in the checkout that owns the repository.
    names = [f".tools/godot/Godot_v{version}-stable_win64.exe/Godot_v{version}-stable_win64_console.exe",
             f".tools/godot/Godot_v{version}-stable_linux.x86_64/Godot_v{version}-stable_linux.x86_64"]
    roots = [source, REPO, Path(git(source, "rev-parse", "--git-common-dir").decode().strip()).resolve().parent]
    for root in dict.fromkeys(roots):
        for name in names:
            if (root / name).is_file():
                return root / name
    found = shutil.which("godot")
    if not found:
        raise Failure("no Godot found; pass --godot or set GODOT_BIN")
    return Path(found)


def engine_problem(version, pinned):
    """Why this engine cannot run the check, or None. The .NET build reports the pinned
    version too, with ".mono." in the string, and must not stand in for the standard one."""
    if ".mono." in version:
        return (f"Godot reports '{version}', which is the .NET build; the check needs the standard {pinned} release. "
                "Pass --godot with it; GODOT_BIN may still point at the engine the managed tests use.")
    if not version.startswith(pinned + "."):
        return f"Godot reports '{version}' but the source pins {pinned}; pass --godot"
    return None


def describe_godot(source, executable):
    version = command_output(str(executable), "--version")
    pinned = (source / ".godot-version").read_text(encoding="utf-8").strip()
    problem = engine_problem(version, pinned)
    if problem:
        raise Failure(problem)
    binaries = [path for path in sorted(executable.parent.iterdir())
                if path.is_file() and path.name.startswith("Godot") and path.suffix in ("", ".exe")]
    return {"version": version, "executable": executable.name, "pinned": pinned, "build": "standard",
            "sha256": {path.name: sha256(path) for path in binaries}}


def build_kit(source, destination, profile):
    """Mirror tools/package-dev.ps1, which needs PowerShell 7."""
    destination.mkdir(parents=True)
    command = ["cargo", "build", "--locked", "-p", "yio", "-p", "yio-godot",
               "--message-format=json-render-diagnostics"]
    if profile == "release":
        command.append("--release")
    started = time.monotonic()
    result = subprocess.run(command, cwd=source, capture_output=True)
    if result.returncode:
        raise Failure("cargo build failed:\n" + result.stderr.decode("utf-8", "replace")[-4000:])
    artifacts = {}
    for line in result.stdout.decode("utf-8", "replace").splitlines():
        record = json.loads(line) if line.startswith("{") else {}
        if record.get("reason") == "compiler-artifact":
            artifacts[record["target"]["name"]] = record
    files = [Path(artifacts["yio"]["executable"])]
    files += [Path(name) for name in artifacts["yio_godot"]["filenames"] if Path(name).suffix in (".dll", ".so")]
    files += [source / name for name in ("crates/cli/templates/使用说明.md", "docs/design/fence.md",
                                         "tools/browser-report.py", "LICENSE")]
    for path in files:
        shutil.copy2(path, destination / path.name)
    return {"source": "built", "profile": profile, "seconds": round(time.monotonic() - started),
            "files": {path.name: {"sha256": sha256(destination / path.name), "bytes": path.stat().st_size} for path in files}}


def add_radius(source):
    """Add the one declaration inside the #swatch rule of the first-screen template."""
    lines = source.split("\n")
    for index, line in enumerate(lines):
        if line.strip().startswith("#swatch {") and line.rstrip().endswith("}"):
            return "\n".join([*lines[:index], line.rstrip()[:-1].rstrip(), f"    {RADIUS}; }}", *lines[index + 1:]])
    raise Failure("the first-screen template has no single-line #swatch rule")


def judge(launches, exists, build_exit=0):
    """Sort a page into loaded, host error, missing file or a failure of the check itself.
    A failed build counts as a missing page whatever an earlier build left behind."""
    if build_exit or not exists:
        return "missing_file"
    results = [launch.get("result") for launch in launches]
    if any(launch.get("error") or launch.get("script_error") or not isinstance(result, dict) or "error" in result
           or not isinstance(result.get("loaded"), bool) for launch, result in zip(launches, results)):
        return "infrastructure"
    return "loaded" if all(result["loaded"] for result in results) else "host_error"


def first_reason(launches):
    for launch in launches:
        if launch.get("error"):
            return launch["error"]
        if launch.get("script_error"):
            return "probe_failed: " + launch["script_error"][:300]
        result = launch.get("result")
        if not isinstance(result, dict):
            return "godot_crashed" if launch.get("exit") else "probe_failed"
        if "error" in result:
            return result["error"]
        if result.get("loaded") is False:
            return result.get("reason", "")
    return ""


def root_cause(status, reason, build_exit, in_catalog):
    if status == "loaded":
        return ""
    if status == "missing_file":
        return "not_in_catalog" if not in_catalog else "build_failed" if build_exit else "entry_not_written"
    if status == "infrastructure":
        return reason if reason in CHECK_CAUSES else "probe_failed"
    for text, key, _ in HOST_CAUSES:
        if text in reason:
            return key
    return "other_host_error"


def single_page_result(build, package, launch):
    """Judge `yio build GAME main` on its own. Only a successful build counts: a failed one
    leaves the entry of an earlier build in place, and loading that says nothing about this step."""
    status = judge([launch], package is not None, build["exit"])
    reason = f"yio build GAME main exited with {build['exit']}" if build["exit"] else first_reason([launch])
    return {"package": package, "load": launch, "status": status, "reason": reason,
            "root_cause": root_cause(status, reason, build["exit"], True)}


# Every later step depends on these commands; a stage that never ran counts as failed.
REQUIRED_COMMANDS = {"first_screen": ("check", "preview", "build"), "rounded": ("check", "preview", "build", "build_single"),
                     "specimens": ("check", "build")}


def failed_commands(report):
    """Name each required command that did not exit 0, as "<stage>.<command>"."""
    return [f"{stage}.{command}" for stage, commands in REQUIRED_COMMANDS.items() for command in commands
            if (report.get("stages", {}).get(stage) or {}).get(command, {"exit": 1})["exit"]]


def verdict(pixels, elements, rounded):
    """Compare sampled pixels with the colors the same renderer reports for the elements.
    A rounded swatch shows the page behind it in the corner; a square one its own color."""
    try:
        swatch, page = elements["swatch"]["background"], elements["page"]["background"]
        found = {"center_is_swatch": pixels["swatch.center"] == swatch, "edge_is_swatch": pixels["swatch.edge"] == swatch,
                 "corner_is_page": pixels["swatch.corner"] == page, "corner_is_swatch": pixels["swatch.corner"] == swatch}
    except (KeyError, TypeError):
        return None
    filled = found["center_is_swatch"] and found["edge_is_swatch"]
    found["rounded_drawn"] = filled and found["corner_is_page"]
    found["square_drawn"] = filled and found["corner_is_swatch"]
    found["as_expected"] = found["rounded_drawn"] if rounded else found["square_drawn"]
    return found


def hex_colors(elements):
    """Chromium reports rgb()/rgba() strings; the Godot probe reports hex."""
    colors = {}
    for key, element in (elements or {}).items():
        channels = re.findall(r"[\d.]+", (element or {}).get("background", ""))
        if len(channels) >= 3 and float(channels[3] if len(channels) > 3 else 1) > 0.99:
            colors[key] = {"background": "".join(f"{round(float(channel)):02x}" for channel in channels[:3])}
    return colors


def screenshot_samples(image, computed):
    """Sample from a browser screenshot the points the Godot probe samples in the viewport."""
    try:
        from PIL import Image
    except ImportError:
        return None
    picture = Image.open(image).convert("RGB")
    pixels = {}
    for key, (x, y) in SAMPLES.items():
        rect = ((computed or {}).get(key.split(".")[0]) or {}).get("rect")
        if not rect:
            continue
        point = (rect[0] + (rect[2] / 2 if x == "center" else x), rect[1] + (rect[3] / 2 if y == "center" else y))
        pixels[key] = "".join(f"{channel:02x}" for channel in picture.getpixel((int(point[0]), int(point[1]))))
    return pixels


def brief(launch):
    """Keep launches small in the report; complete logs stay next to it."""
    result = launch.get("result")
    summary = {key: launch[key] for key in ("exit", "seconds", "error", "detail") if key in launch}
    if not isinstance(result, dict):
        return summary | {"loaded": None}
    return summary | {"loaded": result.get("loaded"), "reason": result.get("reason"), "probe_error": result.get("error"),
                      "godot_errors": launch.get("errors", [])[:3], "stage": result.get("stage"), "image": result.get("image")}


def without_position(reason):
    return re.sub(r" at line \d+ column \d+", "", reason or "")


def compact(value):
    """Drop the CLI's full output; diagnostics are already written next to the report."""
    if isinstance(value, dict):
        return {key: compact(item) for key, item in value.items() if key != "value"}
    return [compact(item) for item in value] if isinstance(value, list) else value


class Check:
    def __init__(self, options):
        self.options = options
        self.out = options.out.resolve()
        (self.out / "logs").mkdir(parents=True, exist_ok=True)
        self.work = Path(tempfile.mkdtemp(prefix="yio-load-check-")).resolve()
        self.game = self.work / "game"
        self.kit = self.work / "kit"
        (self.work / "results").mkdir()
        for root in (options.source, REPO):
            if self.game.is_relative_to(root):
                raise Failure(f"the game must be created outside the repository, not in {self.game}")
        self.browser_version = None
        self.report = {"schema": 1, "time": datetime.now(timezone.utc).isoformat(timespec="seconds"),
                       "checker": describe_source(REPO), "source": describe_source(options.source), "stages": {},
                       "tools": {"os": platform.platform(), "python": platform.python_version()}, "pages": []}

    # Building blocks

    def prepare_kit(self):
        if not self.options.kit:
            return build_kit(self.options.source, self.kit, self.options.profile)
        self.kit = self.options.kit.resolve()
        files = [path for path in sorted(self.kit.iterdir())
                 if path.is_file() and path.name.startswith("yio") and path.suffix in ("", ".exe", ".dll", ".so")]
        return {"source": "prebuilt", "profile": None, "seconds": None,
                "files": {path.name: {"sha256": sha256(path), "bytes": path.stat().st_size} for path in files}}

    def cli(self, label, *arguments):
        """Run the kit's CLI with --json from outside the game and keep what the report needs."""
        name = "yio.exe" if os.name == "nt" else "yio"
        result = subprocess.run([str(self.kit / name), "--json", *map(str, arguments)], cwd=self.work, capture_output=True)
        output = result.stdout.decode("utf-8", "replace")
        try:
            value = json.loads(output) if output.strip() else None
        except json.JSONDecodeError:
            value = None
        value = value if isinstance(value, dict) else None
        diagnostics = (value or {}).get("diagnostics") or []
        if diagnostics:
            (self.out / f"diagnostics-{label}.json").write_text(json.dumps(diagnostics, ensure_ascii=False, indent=1), encoding="utf-8")
        stderr = result.stderr.decode("utf-8", "replace").strip()
        return {"exit": result.returncode,
                "diagnostics": dict(sorted(Counter(f"{item['severity']}:{item['code']}" for item in diagnostics).items())),
                "error": (value or {}).get("error") or stderr[-600:] or None,
                "value": value}

    def reset_build_output(self):
        # Whole-workspace builds keep older generations and fold the previous entry into the
        # new one. Removing the output keeps every hash about one build only.
        for name in ("yio", "yio_resources"):
            shutil.rmtree(self.game / name, ignore_errors=True)

    def output(self, generation):
        """Hash what a build left behind: the entries a game loads through, and the active generation."""
        hashes, root = {}, None
        entries = self.game / "yio"
        if entries.is_dir():
            hashes.update({f"yio/{path.relative_to(entries).as_posix()}": sha256(path)
                           for path in sorted(entries.rglob("*")) if path.is_file()})
        active = self.game / "yio_resources/active.json"
        if generation and active.is_file():
            root = self.game / "yio_resources" / json.loads(active.read_text(encoding="utf-8"))["root"]
            hashes.update({f"active/{path.relative_to(root).as_posix()}": sha256(path)
                           for path in sorted(root.rglob("*")) if path.is_file() and not path.name.startswith(".")})
        return {"files": len(hashes), "sha256": digest(hashes), "file_hashes": hashes}, root

    def page_package(self, res, hashes, root):
        """Describe the entry a page loads through and the package behind it, or None when absent."""
        entry = self.game / res.removeprefix("res://")
        if not entry.is_file():
            return None
        key = entry.relative_to(self.game).as_posix()
        descriptor = json.loads(entry.read_text(encoding="utf-8"))
        info = {"entry": key, "entry_format": descriptor.get("format"), "entry_sha256": hashes.get(key)}
        binary, name = None, None
        if root and descriptor.get("format") == 3:
            folder = "" if descriptor["package"] == "main" else descriptor["package"]
            page = root / "pages" / folder / f"{descriptor['template']}.json"
            if page.is_file():
                info.update(page_format=json.loads(page.read_text(encoding="utf-8")).get("format"),
                            page_sha256=hashes.get(f"active/{page.relative_to(root).as_posix()}"))
            binary, name = root / "ui" / f"{descriptor['package']}.pkg.bin", f"active/ui/{descriptor['package']}.pkg.bin"
            # Since #45 whole builds omit pages/<name>.json and ship the format-2 binary package directly.
            if binary.is_file() and "page_format" not in info:
                info["page_format"] = 2
        elif descriptor.get("format") == 2:
            binary, name = entry.with_name(f"{descriptor.get('template')}.pkg.bin"), f"yio/{descriptor.get('template')}.pkg.bin"
            info["page_format"] = 2
        else:
            info["page_format"] = descriptor.get("format")
        if binary is not None and binary.is_file():
            info.update(binary=name, binary_sha256=sha256(binary))
        return info

    def request(self, page, scene, **extra):
        return dict(scene=scene, path=page["res"], size=page["size"], ids=page["ids"], **extra)

    def launch(self, name, request, scene=None, windowed=False):
        """Start a real Godot process on the game and read what the probe wrote."""
        request = dict(request, out=(self.work / "results" / f"{name}.json").as_posix())
        path = self.work / f"{name}.request.json"
        path.write_text(json.dumps(request), encoding="utf-8")
        command = [str(self.options.godot)]
        command += ["--rendering-method", "gl_compatibility", "--audio-driver", "Dummy"] if windowed else ["--headless"]
        # --quit-after only ends a probe that failed to quit; a page loads within one frame.
        log = self.out / "logs" / f"{name}.log"
        command += ["--resolution", f"{request['size'][0]}x{request['size'][1]}", "--log-file", str(log),
                    "--path", str(self.game), "--quit-after", "600"]
        command += [scene] if scene else []
        command += ["--", path.as_posix()]
        started, launch = time.monotonic(), {}
        if windowed and os.name == "nt":
            # A private desktop keeps the capture window off the screen and away from the keyboard.
            # Nothing is relayed to a console there, so Godot's own log is the only output.
            try:
                code = PrivateDesktop().run([str(windowed_executable(self.options.godot)), *command[1:]], self.work, self.options.timeout)
            except OSError as error:
                return {"error": "godot_start_failed", "detail": str(error)}
            if code is None:
                return {"error": "godot_timeout", "seconds": round(time.monotonic() - started, 1)}
            launch.update(exit=code, desktop="private")
            text = log.read_text(encoding="utf-8", errors="replace") if log.is_file() else ""
        else:
            try:
                process = subprocess.run(command, cwd=self.work, capture_output=True, timeout=self.options.timeout)
            except subprocess.TimeoutExpired:
                return {"error": "godot_timeout", "seconds": round(time.monotonic() - started, 1)}
            except OSError as error:
                return {"error": "godot_start_failed", "detail": str(error)}
            launch["exit"] = process.returncode
            text = (process.stdout + process.stderr).decode("utf-8", "replace")
        launch["seconds"] = round(time.monotonic() - started, 1)
        try:
            launch["result"] = json.loads((self.work / "results" / f"{name}.json").read_text(encoding="utf-8"))
        except (OSError, json.JSONDecodeError):
            launch["result"] = None
        launch["errors"] = [line.strip() for line in text.splitlines() if line.startswith(("ERROR:", "SCRIPT ERROR:"))]
        # The probe is this check's own instrument; a script error in it voids the launch.
        launch["script_error"] = next((line for line in launch["errors"] if line.startswith("SCRIPT ERROR")), None)
        if not (isinstance(launch["result"], dict) and launch["result"].get("loaded")):
            (self.out / "logs" / f"{name}.console.txt").write_text(text, encoding="utf-8")
        return launch

    def browser(self, preview, name, page, rounded):
        """Measure the same page in a browser: computed radius, rectangles and sampled pixels."""
        try:
            from playwright.sync_api import sync_playwright
        except ImportError:
            return {"status": "skipped", "reason": "playwright is not installed"}
        image = self.out / f"{name}-browser.png"
        try:
            with sync_playwright() as playwright:
                browser = playwright.chromium.launch(executable_path=str(self.options.browser) if self.options.browser else None)
                tab = browser.new_page(viewport={"width": page["size"][0], "height": page["size"][1]}, device_scale_factor=1)
                errors = []
                tab.on("pageerror", lambda error: errors.append(str(error)))
                tab.goto(preview.as_uri())
                tab.evaluate("document.fonts.ready")
                computed = tab.evaluate("""ids => Object.fromEntries(ids.map(id => {
                    const element = document.getElementById(id);
                    if (!element) return [id, null];
                    const style = getComputedStyle(element);
                    const rect = element.getBoundingClientRect();
                    return [id, {rect: [rect.x, rect.y, rect.width, rect.height], background: style.backgroundColor,
                        radius: style.borderRadius}]; }))""", page["ids"])
                tab.screenshot(path=str(image))
                self.browser_version = browser.version
                browser.close()
        except Exception as error:  # A missing browser must not fail the whole check.
            return {"status": "failed", "reason": str(error)[:500]}
        pixels = screenshot_samples(image, computed)
        return {"status": "measured", "image": image.name, "errors": errors[:5], "elements": computed, "pixels": pixels,
                "verdict": verdict(pixels, hex_colors(computed), rounded)}

    def page(self, identifier, group, title, res, size, ids=()):
        page = {"id": identifier, "group": group, "title": title, "res": res, "size": size, "ids": list(ids)}
        self.report["pages"].append(page)
        return page

    def judge_page(self, page, build_exit, output, root, in_catalog=True):
        page["package"] = self.page_package(page["res"], output["file_hashes"], root)
        launches = list(page["load"].values())
        page["status"] = judge(launches, page["package"] is not None, build_exit)
        page["reason"] = first_reason(launches)
        page["root_cause"] = root_cause(page["status"], page["reason"], build_exit, in_catalog)

    def appearance(self, page, name, rounded=None):
        """Capture a loaded page in a windowed Godot and, for the first screen, sample its swatch."""
        if page["status"] != "loaded":
            return {"status": "skipped", "reason": "page did not load"}
        if not self.options.capture:
            return {"status": "not requested"}
        image = self.out / name
        image.parent.mkdir(parents=True, exist_ok=True)
        default = "default_scene" in page["load"]
        extra = {"samples": SAMPLES} if page["ids"] else {}
        launch = self.launch(f"{page['group']}.{page['id']}.capture",
                             self.request(page, "default" if default else "fresh", capture=image.as_posix(), **extra),
                             scene=STAGE_SCENE if default else None, windowed=True)
        result = launch.get("result")
        if (launch.get("error") or launch.get("script_error") or not isinstance(result, dict) or not result.get("loaded")
                or (page["ids"] and "pixels" not in result)):
            reason = (launch.get("error") or launch.get("script_error") or (result or {}).get("reason")
                      or (result or {}).get("error") or f"Godot exit {launch.get('exit')}")
            return {"status": "failed", "reason": reason}
        appearance = {"status": "captured", "image": image.relative_to(self.out).as_posix(), "seconds": launch["seconds"]}
        if page["ids"]:
            appearance.update(pixels=result.get("pixels"), verdict=verdict(result.get("pixels"), result.get("elements"), rounded))
        return appearance

    # Stages

    def install(self):
        self.game.mkdir()
        (self.game / "project.godot").write_text(PROJECT, encoding="utf-8", newline="\n")
        (self.game / "main.tscn").write_text(MAIN_SCENE, encoding="utf-8", newline="\n")
        init = self.cli("game.init", "init", self.game)
        if init["exit"]:
            raise Failure(f"yio init failed: {init['error']}")
        version = self.cli("game.version", "version", "--root", self.game)["value"] or {}
        # The probe is scaffolding, added the way tools/test-consumer.ps1 adds its own.
        shutil.copy2(PROBE, self.game / "load_probe.gd")
        with open(self.game / "project.godot", "a", encoding="utf-8", newline="\n") as project:
            project.write("\n[autoload]\n\nYioLoadProbe=\"*res://load_probe.gd\"\n")
        self.report["game"] = {"yio": {key: version.get(key) for key in ("cli", "host", "page_format")},
                               "init": {"exit": init["exit"], "version": (init["value"] or {}).get("version")},
                               "dotnet": (self.game / "addons/yio/dotnet").is_dir()}

    def first_screen(self):
        stage = self.report["stages"]["first_screen"] = {}
        page = self.page("main", "first_screen", "默认首屏", "res://yio/main.json", FIRST_SCREEN["size"], FIRST_SCREEN["ids"])
        stage["check"] = self.cli("first-screen.check", "check", self.game)
        stage["check"]["wrote_build_output"] = (self.game / "yio").exists()
        stage["build"] = self.cli("first-screen.build", "build", self.game)
        stage["output"], root = self.output(generation=True)
        page["load"] = {
            "default_scene": self.launch("first-screen.default", self.request(page, "default", samples=SAMPLES), scene=STAGE_SCENE),
            "load_page": self.launch("first-screen.load_page", self.request(page, "fresh"))}
        self.judge_page(page, stage["build"]["exit"], stage["output"], root)
        page["appearance"] = self.appearance(page, "first-screen-godot.png", rounded=False)
        stage["preview"] = self.cli("first-screen.preview", "preview", self.game)
        page["browser"] = (self.browser(Path(stage["preview"]["value"]["path"]), "first-screen", page, rounded=False)
                           if stage["preview"]["exit"] == 0 and stage["preview"]["value"]
                           else {"status": "failed", "reason": stage["preview"]["error"]})

    def rounded(self):
        stage = self.report["stages"]["rounded"] = {}
        page = self.page("main+radius", "rounded", f"首屏加一行 {RADIUS}", "res://yio/main.json", FIRST_SCREEN["size"], FIRST_SCREEN["ids"])
        source = self.game / "ui/main.html"
        original = source.read_text(encoding="utf-8")
        edited = add_radius(original)
        stage["edit"] = {"file": "ui/main.html", "declaration": RADIUS, "diff": "".join(difflib.unified_diff(
            original.splitlines(True), edited.splitlines(True), "ui/main.html（默认）", "ui/main.html（加一行）", n=1))}
        source.write_text(edited, encoding="utf-8", newline="\n")
        try:
            # Nothing of the first screen's build may stand in for this page's.
            self.reset_build_output()
            stage["check"] = self.cli("rounded.check", "check", self.game)
            stage["preview"] = self.cli("rounded.preview", "preview", self.game)
            stage["build"] = self.cli("rounded.build", "build", self.game)
            stage["output"], root = self.output(generation=True)
            page["load"] = {
                "default_scene": self.launch("rounded.default", self.request(page, "default", samples=SAMPLES), scene=STAGE_SCENE),
                "load_page": self.launch("rounded.load_page", self.request(page, "fresh"))}
            self.judge_page(page, stage["build"]["exit"], stage["output"], root)
            page["appearance"] = self.appearance(page, "rounded-godot.png", rounded=True)
            page["browser"] = (self.browser(Path(stage["preview"]["value"]["path"]), "rounded", page, rounded=True)
                               if stage["preview"]["exit"] == 0 and stage["preview"]["value"]
                               else {"status": "failed", "reason": stage["preview"]["error"]})
            # `yio build GAME main` writes a different entry than the whole-workspace build does.
            stage["build_single"] = self.cli("rounded.build-single", "build", self.game, "main")
            stage["output_single"], _ = self.output(generation=False)
            page["single_page"] = single_page_result(
                stage["build_single"], self.page_package(page["res"], stage["output_single"]["file_hashes"], None),
                self.launch("rounded.single", self.request(page, "fresh")))
        finally:
            source.write_text(original, encoding="utf-8", newline="\n")
            self.reset_build_output()

    def specimens(self):
        stage = self.report["stages"]["specimens"] = {}
        # Bring the museum into the game the way a project would: copy its UI next to the game's
        # own pages and keep both registered in one workspace.
        museum = self.options.source / MUSEUM_UI
        manifest_path = self.game / "ui/yio.workspace.json"
        own = json.loads(manifest_path.read_text(encoding="utf-8"))
        shutil.copytree(museum, self.game / "ui", dirs_exist_ok=True, ignore=shutil.ignore_patterns("yio.workspace.json"))
        museum_manifest = json.loads((museum / "yio.workspace.json").read_text(encoding="utf-8"))
        museum_manifest["packages"] = own["packages"] + museum_manifest["packages"]
        manifest_path.write_text(json.dumps(museum_manifest, ensure_ascii=False, indent=2), encoding="utf-8")
        stage["check"] = self.cli("specimens.check", "check", self.game)
        stage["build"] = self.cli("specimens.build", "build", self.game)
        stage["output"], root = self.output(generation=True)
        catalog = ((stage["build"]["value"] or stage["check"]["value"] or {}).get("catalog")) or {}
        known = catalog.get("pages") or {}
        stage["catalog"] = {"pages": {name: len(names) for name, names in known.items()}, "design": catalog.get("design")}
        with open(self.options.source / SPECIMENS, encoding="utf-8", newline="") as table:
            rows = list(csv.DictReader(table, delimiter="\t"))
        stage["specimens"] = len(rows)
        size = [catalog["design"][axis] for axis in ("w", "h")] if catalog.get("design") else FIRST_SCREEN["size"]
        pages = [(self.page("main", "specimens", "默认首屏（与标本同批构建）", "res://yio/main.json", FIRST_SCREEN["size"], FIRST_SCREEN["ids"]), "main")]
        for row in rows:
            owner = next((name for name, names in known.items() if row["id"] in names), None)
            # Without a catalog from either command there is nothing to look the page up in.
            owner = owner if known else "main"
            pages.append((self.page(row["id"], "specimens", row["title"],
                                    "res://yio/" + (f"{owner}/" if owner not in (None, "main") else "") + f"{row['id']}.json", size), owner))
        for page, owner in pages:
            page["load"] = {"load_page": self.launch(f"specimens.{page['id']}", self.request(page, "fresh"))}
            self.judge_page(page, stage["build"]["exit"], stage["output"], root, in_catalog=owner is not None)
            if page["status"] == "loaded" and page["id"] != "main":
                page["appearance"] = self.appearance(page, f"specimens/{page['id']}.png")


def summarize(report):
    """Decide the verdict from what was recorded: commands first, then loads, then pixels."""
    pages = report["pages"]
    first = next(page for page in pages if page["group"] == "first_screen")
    rounded = next(page for page in pages if page["group"] == "rounded")
    specimens = [page for page in pages if page["group"] == "specimens" and page["id"] != "main"]
    failures = [page for page in pages if page["status"] != "loaded"]
    causes = Counter((page["root_cause"], without_position(page["reason"])) for page in failures)
    loaded = sum(page["status"] == "loaded" for page in specimens)
    # A page that loads but cannot be captured is a failure of the check, not of the page.
    complete = all(page["status"] != "infrastructure" and (page.get("appearance") or {}).get("status") != "failed" for page in pages)
    failed = failed_commands(report)
    browser = rounded.get("browser") or {}
    browser_rounded = (browser.get("status") == "measured"
                       and ((browser.get("elements") or {}).get("swatch") or {}).get("radius") == "8px"
                       and bool((browser.get("verdict") or {}).get("rounded_drawn")))
    drawn = (rounded["status"] == "loaded" and rounded["single_page"]["status"] == "loaded"
             and bool(((rounded.get("appearance") or {}).get("verdict") or {}).get("rounded_drawn")))
    pass_ = {"commands_succeeded": not failed, "failed_commands": failed,
             "first_screen": first["status"] == "loaded", "rounded_drawn": drawn, "browser_rounded": browser_rounded,
             "specimens": f"{loaded}/{len(specimens)}", "no_infrastructure_failure": complete}
    pass_["all"] = (not failed and pass_["first_screen"] and drawn and browser_rounded
                    and loaded == len(specimens) > 0 and complete)
    report["summary"] = {
        "status": dict(Counter(page["status"] for page in pages)),
        "root_causes": [{"key": key, "label": CAUSE_LABELS.get(key, key), "reason": reason, "pages": count,
                         "ids": [page["id"] for page in failures if page["root_cause"] == key and without_position(page["reason"]) == reason]}
                        for (key, reason), count in sorted(causes.items(), key=lambda item: (-item[1], item[0]))],
        "families": {f"{prefix} {name}": f"{sum(page['status'] == 'loaded' for page in family)}/{len(family)}"
                     for prefix, name in FAMILIES.items()
                     if (family := [page for page in specimens if page["id"].startswith(prefix)])},
        "pass": pass_}


def compare(report, baseline):
    """Describe this run against an earlier report, page by page."""
    before = {(page["group"], page["id"]): page for page in baseline.get("pages", [])}
    after = {(page["group"], page["id"]): page for page in report["pages"]}

    def state(page):
        return None if page is None else {"status": page["status"], "root_cause": page["root_cause"], "reason": page["reason"]}

    def cause(page):
        # None is a page the report does not have; "" is the empty cause of a page that loads.
        return None if page is None else page["root_cause"]

    changes = []
    for key, page in after.items():
        old = before.get(key)
        if old is None:
            kind = "added"
        elif cause(old) == cause(page) and old["status"] == page["status"]:
            kind = "unchanged"
        elif page["status"] == "loaded":
            kind = "improved"
        elif old["status"] == "loaded":
            kind = "regressed"
        else:
            kind = "changed"
        changes.append({"group": key[0], "id": key[1], "kind": kind, "before": state(old), "after": state(page)})
    changes += [{"group": key[0], "id": key[1], "kind": "removed", "before": state(page), "after": None}
                for key, page in before.items() if key not in after]
    moved = [change for change in changes if change["kind"] != "unchanged"]
    # Which cause pages moved away from, and to; None means the page is absent on that side.
    routes = Counter((change["before"]["root_cause"] if change["before"] else None,
                      change["after"]["root_cause"] if change["after"] else None) for change in moved)
    bundles = ((baseline.get("stages", {}).get("specimens", {}).get("output") or {}).get("sha256"),
               report["stages"]["specimens"]["output"]["sha256"])
    return {"commit": baseline.get("source", {}).get("commit"), "dirty": baseline.get("source", {}).get("dirty"),
            "kinds": dict(Counter(change["kind"] for change in changes)),
            "bundle_sha256": {"before": bundles[0], "after": bundles[1], "same": bundles[0] == bundles[1]},
            "not_unchanged": moved,
            "by_root_cause": [{"before": old, "after": new, "pages": count,
                               "ids": [change["id"] for change in moved
                                       if (change["before"]["root_cause"] if change["before"] else None,
                                           change["after"]["root_cause"] if change["after"] else None) == (old, new)]}
                              for (old, new), count in sorted(routes.items(), key=lambda item: (-item[1], str(item[0])))]}


def route_label(key, run):
    """Name a cause in the baseline comparison; None is a page that report does not have."""
    if key is None:
        return f"（{run}没有此页）"
    return "加载成功" if key == "" else CAUSE_LABELS.get(key, key)


def yes(value):
    return "通过" if value else "未通过"


def commands_line(failed):
    return "通过" if not failed else "未通过（" + "、".join(failed) + "）"


def cli_line(record):
    if not record["diagnostics"]:
        return f"退出码 {record['exit']}，无诊断"
    severities = Counter(key.split(":")[0] for key, count in record["diagnostics"].items() for _ in range(count))
    counts = "、".join(f"{name} {severities[name]} 条" for name in ("error", "warning") if severities[name])
    return f"退出码 {record['exit']}，{counts}"


def load_line(page):
    words = {True: "成功", False: "失败", None: "无结论"}
    parts = []
    for name, launch in page.get("load", {}).items():
        state = words[launch.get("loaded")]
        parts.append(f"{state}（{LAUNCHES[name]}）" if len(page["load"]) > 1 or name != "load_page" else state)
    if "single_page" in page:
        single = page["single_page"]
        state = "构建失败，这一步没有入口" if single["root_cause"] == "build_failed" else words[single["status"] == "loaded"]
        parts.append(f"{state}（单页构建后调用 load_page）")
    reasons = [clean(record["reason"]) for record in (page, page.get("single_page")) if record and record.get("root_cause") and record.get("reason")]
    return "、".join(parts) + (f"；原因：{'；'.join(reasons)}" if reasons else "")


def browser_line(page):
    browser = page.get("browser") or {}
    if browser.get("status") != "measured":
        return f"未测量（{browser.get('reason', browser.get('status'))}）"
    swatch = (browser.get("elements") or {}).get("swatch") or {}
    drawn = (browser.get("verdict") or {}).get("rounded_drawn")
    return f"计算样式圆角 {swatch.get('radius')}，截图采样{'与圆角一致' if drawn else '未能确认圆角'}"


def page_format(package):
    package = package or {}
    value = package.get("page_format")
    if value is None and package.get("entry_format") == 3 and package.get("binary"):
        value = 2
    return f"格式 {value}" if value else "未产出"


def clean(reason):
    return without_position(reason).replace("|", "\\|") or "—"


def write_summary(check):
    report = check.report
    source, tools, game, stages = report["source"], report["tools"], report.get("game", {}), report["stages"]
    summary = report["summary"]
    first = next(page for page in report["pages"] if page["group"] == "first_screen")
    rounded = next(page for page in report["pages"] if page["group"] == "rounded")
    spec = stages["specimens"]
    yio, godot = game.get("yio", {}), tools["godot"]
    cli = "yio.exe" if os.name == "nt" else "yio"
    state = f"（含未提交修改 {len(source['changed_files'])} 个文件）" if source["dirty"] else "（工作区干净）"
    # Failures that share a cause get one letter here, which the per-page table refers to.
    letters = {(cause["key"], cause["reason"]): string.ascii_uppercase[index]
               for index, cause in enumerate(summary["root_causes"])}
    lines = [
        "# 标准 Godot 加载检查", "",
        f"被测提交 `{source['commit'][:12]}`{state}，检查脚本所在提交 `{report['checker']['commit'][:12]}`。",
        f"Godot `{godot['version']}`，命令行 {yio.get('cli')}，宿主 {yio.get('host')}，页面包格式 {yio.get('page_format')}，"
        f"安装时{'启用了' if game.get('dotnet') else '没有启用'} Godot .NET 宿主。", "",
        "```sh",
        "python tools/load-check.py --source <检出目录> --capture --baseline <上一份 report.json>",
        "```", "",
        "## 结论", "", "| 通过条件 | 结果 |", "| --- | --- |",
        f"| 必测命令全部成功 | {commands_line(summary['pass']['failed_commands'])} |",
        f"| 默认首屏可加载 | {yes(summary['pass']['first_screen'])} |",
        f"| 合法圆角可绘制（加载成功且色块四角露出页面底色） | {yes(summary['pass']['rounded_drawn'])} |",
        f"| 圆角在浏览器预览里生效 | {yes(summary['pass']['browser_rounded'])} |",
        f"| {spec['specimens']} 个标本可加载 | {summary['pass']['specimens']} |",
        f"| 没有基础设施失败 | {yes(summary['pass']['no_infrastructure_failure'])} |", "",
        f"截图方式：{CAPTURE_MODE[report.get('capture', 'not requested')]}。", "",
        "## 三段实测", "", "| 实测项 | 结果 |", "| --- | --- |",
        f"| 默认首屏 check / build | {cli_line(stages['first_screen']['check'])} / {cli_line(stages['first_screen']['build'])} |",
        f"| 默认首屏在游戏里加载 | {load_line(first)} |",
        f"| 圆角页 check | {cli_line(stages['rounded']['check'])} |",
        f"| 圆角页浏览器预览 | {browser_line(rounded)} |",
        f"| 圆角页 build（整包 / 单页） | {cli_line(stages['rounded']['build'])}，{page_format(rounded['package'])} / "
        f"{cli_line(stages['rounded']['build_single'])}，{page_format(rounded['single_page']['package'])} |",
        f"| 圆角页在游戏里加载 | {load_line(rounded)} |",
        f"| 标本 check / build | {cli_line(spec['check'])} / {cli_line(spec['build'])} |",
        f"| 标本在游戏里加载 | {summary['pass']['specimens']} |", "",
        "## 圆角页的唯一改动", "", "```diff", stages["rounded"]["edit"]["diff"].rstrip("\n"), "```", "",
        "## 散列", "", "| 对象 | SHA-256 |", "| --- | --- |",
        f"| Godot `{godot['executable']}` | `{godot['sha256'].get(godot['executable'], '')}` |",
    ]
    lines += [f"| 开发包 `{name}` | `{info['sha256']}` |" for name, info in report["kit"]["files"].items()
              if name == cli or name.endswith((".dll", ".so"))]
    lines += [
        f"| 页面包（入口加当前生效的资源代，共 {spec['output']['files']} 个文件） | `{spec['output']['sha256']}` |",
        f"| 标本馆二进制包 ui/museum.pkg.bin | `{spec['output']['file_hashes'].get('active/ui/museum.pkg.bin', '')}` |", "",
        "每页的入口散列和完整诊断见同目录的 report.json 与 diagnostics-*.json。", "",
        "## 按类别", "", "| 类别 | 可加载 |", "| --- | --- |",
    ]
    lines += [f"| {name} | {count} |" for name, count in summary["families"].items()]
    lines += ["", "## 按根因汇总", "", "| 编号 | 根因 | 宿主给出的原因 | 页数 | 页面 |", "| --- | --- | --- | --- | --- |"]
    lines += [f"| {string.ascii_uppercase[index]} | {cause['label']}（`{cause['key']}`） | {clean(cause['reason'])} | "
              f"{cause['pages']} | {' '.join(cause['ids'])} |" for index, cause in enumerate(summary["root_causes"])]
    if not summary["root_causes"]:
        lines.append("| — | 无失败页 | — | 0 | |")
    lines += ["", "## 逐页结果", "", "| 组 | 页面 | 标题 | 状态 | 根因 | 原因 | 外观 |", "| --- | --- | --- | --- | --- | --- | --- |"]
    for page in report["pages"]:
        lines.append(f"| {GROUPS[page['group']]} | {page['id']} | {page['title']} | {PAGE_STATUS.get(page['status'], page['status'])} | "
                     f"{letters.get((page['root_cause'], without_position(page['reason'])), '—')} | {clean(page['reason'])} | "
                     f"{APPEARANCE.get((page.get('appearance') or {}).get('status'), '—')} |")
    if baseline := report.get("baseline"):
        kinds = baseline["kinds"]
        lines += ["", "## 相对基线", "",
                  f"基线提交 `{baseline['commit'][:12]}`。逐页比较：改善 {kinds.get('improved', 0)}，退步 {kinds.get('regressed', 0)}，"
                  f"失败原因变化 {kinds.get('changed', 0)}，新增 {kinds.get('added', 0)}，移除 {kinds.get('removed', 0)}，不变 {kinds.get('unchanged', 0)}。"
                  f"页面包散列{'相同' if baseline['bundle_sha256']['same'] else '不同'}"
                  f"（基线 `{baseline['bundle_sha256']['before']}`，本次 `{baseline['bundle_sha256']['after']}`）。", "",
                  "| 基线根因 | 本次根因 | 页数 | 页面 |", "| --- | --- | --- | --- |"]
        lines += [f"| {route_label(route['before'], '基线')} | {route_label(route['after'], '本次')} | "
                  f"{route['pages']} | {' '.join(route['ids'])} |" for route in baseline["by_root_cause"]]
        if not baseline["by_root_cause"]:
            lines.append("| — | — | 0 | 逐页状态与根因都和基线相同 |")
    (check.out / "summary.md").write_text("\n".join(lines) + "\n", encoding="utf-8")


def run(options):
    check = report = failure = None
    try:
        check = Check(options)
        report = check.report
        options.godot = find_godot(options.source, options.godot)
        report["tools"].update(godot=describe_godot(options.source, options.godot),
                               rustc=command_output("rustc", "--version"), cargo=command_output("cargo", "--version"))
        report["kit"] = check.prepare_kit()
        check.install()
        check.first_screen()
        check.rounded()
        check.specimens()
        report["tools"]["browser"] = check.browser_version
        report["capture"] = ("private desktop" if os.name == "nt" else "window") if options.capture else "not requested"
        for page in report["pages"]:
            page["load"] = {name: brief(launch) for name, launch in page.get("load", {}).items()}
            if "single_page" in page:
                page["single_page"]["load"] = brief(page["single_page"]["load"])
        summarize(report)
        if options.baseline:
            report["baseline"] = compare(report, json.loads(options.baseline.read_text(encoding="utf-8")))
    except Failure as error:
        failure = str(error)
    except Exception:  # Anything else still leaves a report to look at.
        traceback.print_exc()
        failure = "the check crashed; see the traceback above"
    if report:
        if failure:
            report["failure"] = failure
        (check.out / "report.json").write_text(json.dumps(compact(report), ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
        if "summary" in report:
            write_summary(check)
    if check and (options.keep or (failure and (check.game / "project.godot").exists())):
        print(f"kept the game and kit in {check.work}")
    elif check:
        shutil.rmtree(check.work, ignore_errors=True)
    if failure:
        print(f"yio load check: {failure}", file=sys.stderr)
        return 2
    passed = report["summary"]["pass"]
    rounded = next(page for page in report["pages"] if page["group"] == "rounded")
    print(f"report: {check.out / 'summary.md'}")
    print(f"first screen {report['pages'][0]['status']}; rounded page {rounded['status']}; "
          f"specimens {passed['specimens']}; pass conditions {'met' if passed['all'] else 'not met'}")
    return 0 if passed["all"] else 1


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--source", type=Path, default=REPO, help="checkout or worktree to build and test (default: this repository)")
    parser.add_argument("--out", type=Path, help="where report.json, summary.md and logs go (default: <source>/target/load-check)")
    parser.add_argument("--godot", type=Path, help="pinned Godot executable (default: GODOT_BIN, .tools/godot, then PATH)")
    parser.add_argument("--kit", type=Path, help="use this development package instead of building one")
    parser.add_argument("--profile", choices=("debug", "release"), default="debug", help="cargo profile of the development package")
    parser.add_argument("--browser", type=Path, help="Chromium-based executable for the browser reference (default: Playwright's)")
    parser.add_argument("--baseline", type=Path, help="an earlier report.json to compare this run against")
    parser.add_argument("--capture", action="store_true", help="also open a window and save pixels of every page that loads")
    parser.add_argument("--timeout", type=float, default=120, help="seconds each Godot process may take")
    parser.add_argument("--keep", action="store_true", help="keep the temporary game and kit")
    options = parser.parse_args()
    options.source = options.source.resolve()
    options.out = (options.out or options.source / "target" / "load-check").resolve()
    return run(options)


if __name__ == "__main__":
    sys.exit(main())
