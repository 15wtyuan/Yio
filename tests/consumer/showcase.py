"""Run the showcase from a separately installed game; capture Chromium and Godot frames."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
from xml.sax.saxutils import escape
from PIL import Image, ImageChops, ImageDraw, ImageStat
from playwright.sync_api import sync_playwright
from godot_capture import run_godot

parser = argparse.ArgumentParser()
for name in ("kit", "godot", "evidence"):
    parser.add_argument(name, type=lambda p: Path(p).resolve())
parser.add_argument("--browser")
parser.add_argument("--templates", type=lambda p: Path(p).resolve())
parser.add_argument("--export", type=lambda p: Path(p).resolve())
args = parser.parse_args()
repo = Path(__file__).resolve().parents[2]
exe = "yio.exe" if os.name == "nt" else "yio"
cli = args.kit / exe
out = args.evidence
godot_shots = out / "godot"
browser_shots = out / "browser"
for directory in (godot_shots, browser_shots):
    directory.mkdir(parents=True, exist_ok=True)


def run(command, cwd, log=None):
    proc = subprocess.run(
        list(map(str, command)),
        cwd=cwd,
        capture_output=True,
        encoding="utf-8",
        errors="replace",
        timeout=360,
    )
    if log:
        log.write_text(proc.stdout + proc.stderr, encoding="utf-8")
    if proc.returncode:
        raise RuntimeError(
            f"{command[0]} ({proc.returncode})\n{proc.stderr[-2200:]}\n{proc.stdout[-800:]}"
        )
    return proc.stdout


def check_hover_lift(page, selector, lift):
    target = page.locator(selector).first
    page.mouse.move(0, 0)
    target.scroll_into_view_if_needed()
    bounds = target.bounding_box()
    face_y = target.locator(":scope > *").first.bounding_box()["y"]
    x = bounds["x"] + bounds["width"] / 2
    bottom = bounds["y"] + bounds["height"]
    for offset, mouse_y in ((-lift, bottom - 0.5), (0, bottom + 1.5)):
        page.mouse.move(x, mouse_y)
        stable = target.evaluate("""async (hit, [hitY, faceY, offset]) => {
            const frame = () => new Promise(requestAnimationFrame);
            const face = hit.firstElementChild;
            await frame();
            const animations = face.getAnimations();
            if (!animations.some(a => a.transitionProperty === 'transform')) return false;
            await Promise.all(animations.map(animation => animation.finished));
            for (let i = 0; i < 12; i++) {
                await frame();
                if (hit.matches(':hover') !== (offset !== 0) ||
                    Math.abs(hit.getBoundingClientRect().y - hitY) > 0.02 ||
                    Math.abs(face.getBoundingClientRect().y - faceY - offset) > 0.02) return false;
            }
            return true;
        }""", [bounds["y"], face_y, offset])
        assert stable, (selector, offset)
    return x, bottom - 0.5


def capture_browser(url, catalog):
    records = []
    with sync_playwright() as p:
        browser = p.chromium.launch(executable_path=args.browser)
        try:
            page = browser.new_page(
                viewport={"width": 1920, "height": 1080}, device_scale_factor=0.5
            )
            errors = []
            page.on("pageerror", lambda err: errors.append(str(err)))
            page.on(
                "response",
                lambda response: errors.append(f"{response.status} {response.url}")
                if response.status >= 400
                else None,
            )
            for entry in catalog:
                name = entry["name"]
                page.goto(url + entry["url"], wait_until="networkidle")
                page.evaluate("document.fonts.ready")
                result = None
                bounds = None
                if name == "inventory":
                    check_hover_lift(page, ".btn-use", 1)
                    rows = page.locator("#inv-list > [role=listitem]")
                    assert rows.count() == 120
                    rows.nth(2).click()
                    result = page.locator("#inv-name").inner_text()
                    assert result == "潮汐宝石"
                    bounds = page.locator("#inv-icon").evaluate(
                        "n=>{const r=n.getBoundingClientRect();return [r.left,r.top,r.right,r.bottom].map(v=>Math.round(v*devicePixelRatio))}"
                    )
                elif name == "shop":
                    check_hover_lift(page, ".product", 6)
                    page.locator("#buy-1").click()
                    page.locator("#buy-confirm").click()
                    result = page.locator("#shop-credit").get_attribute("aria-valuenow")
                    assert result == "4170"
                elif name == "mail":
                    rows = page.locator("#mail-list > [role=listitem]")
                    assert rows.count() == 100
                    rows.nth(1).click()
                    result = page.locator("#mail-subject").inner_text()
                    assert result == "本赛季排名结算完毕"
                elif name == "stress":
                    for selector in ("#btn-st-make", "#btn-st-follow", "#btn-st-hide"):
                        page.locator(selector).click()
                    result = page.locator("#st-read").inner_text()
                    assert "250" in result
                elif name == "layout-anim":
                    page.locator("#btn-fold").click()
                    page.wait_for_timeout(650)
                    result = round(page.locator("#fold-body").bounding_box()["height"])
                    assert result == 200
                elif name == "texture-lab":
                    for selector in ("#btn-grp-a", "#btn-grp-a", "#btn-refresh"):
                        page.locator(selector).click()
                    result = page.locator("#ro-evicted").inner_text()
                elif name == "form":
                    page.locator("#g-f").click()
                elif name == "settings":
                    page.locator("#tab-graphics").click()
                    page.locator("#gfx-fullscreen").click()
                elif name == "home":
                    page.wait_for_function(
                        "Array.from(document.querySelectorAll('.nav-card')).every(n=>getComputedStyle(n).opacity==='1')"
                    )
                    check_hover_lift(page, "#nav-settings", 3)
                    hero_edge = check_hover_lift(page, "#hero-inventory", 1)
                await_ready = page.locator("body").evaluate(
                    "root=>root.getBoundingClientRect().width"
                )
                assert await_ready > 0 and not errors, (name, errors)
                page.screenshot(path=browser_shots / (name + ".png"))
                record = {
                    "page": name,
                    "elements": page.locator("body *").count(),
                    "action": result,
                }
                if bounds:
                    record["iconBounds"] = bounds
                if name == "home":
                    page.mouse.move(*hero_edge)
                    page.locator("#hero-inventory .button-face").evaluate(
                        "face => Promise.all(face.getAnimations().map(animation => animation.finished))"
                    )
                    page.mouse.click(*hero_edge)
                    page.wait_for_url("**/inventory.html")
                    record["navigation"] = "inventory"
                elif name == "component-lab":
                    page.locator("#cl-nav #nav-shop").click()
                    page.wait_for_url("**/shop.html")
                    record["navigation"] = "shop"
                records.append(record)
        finally:
            browser.close()
    return records


def compare_inventory_icon(game_bounds, browser_bounds):
    def crop(folder, bounds):
        with Image.open(folder / "inventory.png") as shot:
            return (
                shot.convert("RGB")
                .crop(bounds)
                .resize((64, 64), Image.Resampling.LANCZOS)
            )

    actual = crop(godot_shots, game_bounds)
    reference = crop(browser_shots, browser_bounds)

    def error(image):
        return sum(ImageStat.Stat(ImageChops.difference(image, reference)).mean) / 3

    upright = error(actual)
    inverted = error(actual.transpose(Image.Transpose.FLIP_TOP_BOTTOM))
    assert upright < 12 and upright < inverted * 0.65, (
        "inventory icon orientation",
        upright,
        inverted,
    )
    return {
        "meanChannelError": round(upright, 3),
        "verticallyFlippedError": round(inverted, 3),
    }


def contact_sheets(names):
    for first in range(0, len(names), 6):
        group = names[first : first + 6]
        sheet = Image.new("RGB", (980, 38 + len(group) * 303), "#14202b")
        draw = ImageDraw.Draw(sheet)
        draw.text((12, 10), "GODOT  /  desktop game", fill="#f1e9d8")
        draw.text((502, 10), "CHROMIUM  /  design preview", fill="#f1e9d8")
        for i, name in enumerate(group):
            y = 38 + i * 303
            draw.text((12, y), name, fill="#f4d398")
            for x, source in [(10, godot_shots), (500, browser_shots)]:
                with Image.open(source / (name + ".png")) as image:
                    sheet.paste(
                        image.convert("RGB").resize(
                            (470, 265), Image.Resampling.LANCZOS
                        ),
                        (x, y + 22),
                    )
        sheet.save(out / f"comparison-{first // 6 + 1}.webp", quality=88, method=6)


with tempfile.TemporaryDirectory(prefix="yio-showcase-") as scratch:
    game = Path(scratch) / "showcase"
    shutil.copytree(repo / "examples/showcase", game)

    def yio(*cmd):
        return json.loads(run([cli, "--json", "--root", game, *cmd], game))

    yio("init", "--dotnet")
    expected = {p.stem for p in (game / "ui/showcase").glob("*.html")}
    names = set(yio("show", "showcase")["pages"])
    assert names == expected and len(names) == 22
    warnings = yio("check").get("diagnostics", [])
    yio("build")
    feed = args.godot.parent / "GodotSharp/Tools/nupkgs"
    (game / "NuGet.Config").write_text(
        f'<configuration><packageSources><clear/><add key="Godot" value="{escape(str(feed))}"/><add key="nuget.org" value="https://api.nuget.org/v3/index.json"/></packageSources></configuration>'
    )
    run(["dotnet", "build", "YioGame.csproj", "--nologo", "-v:q"], game)
    import_log = run_godot(
        [
            args.godot,
            "--headless",
            "--path",
            game,
            "--import",
            "--frame-delay",
            "1000",
            "--log-file",
            game / "import.log",
        ],
        game,
        timeout=360,
    )
    (out / "import.log").write_text(import_log, encoding="utf-8")
    log = run_godot(
        [
            args.godot,
            "--path",
            game,
            "--resolution",
            "960x540",
            "--rendering-method",
            "gl_compatibility",
            "--fixed-fps",
            "60",
            "--log-file",
            out / "game.log",
            "--quit-after",
            "3600",
            "--",
            "--audit",
            godot_shots,
        ],
        game,
        timeout=360,
    )
    assert "YIO_SHOWCASE_OK 22" in log and "ERROR:" not in log
    native = json.loads((godot_shots / "godot.json").read_bytes())
    assert {x["page"] for x in native["pages"]} == names
    url = yio("preview", "--serve", "--port", "0")["url"]
    try:
        from urllib.request import urlopen

        with urlopen(url + "/api/workspace.json", timeout=8) as f:
            workspace = json.load(f)
        pkg = next(p for p in workspace["packages"] if p["name"] == "showcase")
        web = capture_browser(url, pkg["pages"])
    finally:
        yio("preview", "--stop")
    components = sorted(
        p.stem for p in (game / "ui/showcase/components").glob("*.html")
    )
    assert len(components) == 6 and {x["page"] for x in web} == names
    if args.export:
        assert args.templates, "--export requires --templates"
        windows = os.name == "nt"
        platform = "Windows Desktop" if windows else "Linux"
        template = "windows_release_x86_64.exe" if windows else "linux_release.x86_64"
        (game / "export_presets.cfg").write_text(
            f'[preset.0]\nname="Desktop"\nplatform="{platform}"\nrunnable=true\nexport_filter="all_resources"\ninclude_filter=""\nexclude_filter=""\nexport_path=""\n[preset.0.options]\ncustom_template/release="{(args.templates / template).as_posix()}"\nbinary_format/architecture="x86_64"\ntexture_format/s3tc_bptc=true\napplication/modify_resources=false\n'
        )
        args.export.mkdir(parents=True, exist_ok=True)
        binary = args.export / ("YioShowcase.exe" if windows else "YioShowcase.x86_64")
        export_log = run_godot(
            [
                args.godot,
                "--headless",
                "--path",
                game,
                "--log-file",
                game / "export.log",
                "--export-release",
                "Desktop",
                binary,
            ],
            game,
            timeout=360,
        )
        (out / "export.log").write_text(export_log, encoding="utf-8")
        assert binary.is_file() and "ERROR:" not in (out / "export.log").read_text(
            encoding="utf-8"
        )
        recheck = Path(scratch) / "player-frames"
        player_log = run_godot(
            [
                binary,
                "--resolution",
                "960x540",
                "--fixed-fps",
                "60",
                "--log-file",
                Path(scratch) / "player.log",
                "--quit-after",
                "3600",
                "--",
                "--audit",
                recheck,
            ],
            Path(scratch),
            timeout=360,
        )
        assert (recheck / "godot.json").is_file(), player_log[-1500:]
        shipped = json.loads((recheck / "godot.json").read_bytes())
        assert {x["page"] for x in shipped["pages"]} == names and shipped["checks"][
            "shop"
        ] == 4170
        licenses = args.export / "licenses"
        licenses.mkdir(exist_ok=True)
        shutil.copy(game / "CREDITS.md", args.export)
        shutil.copy(repo / "LICENSE", licenses / "Yio-MIT.txt")
        shutil.copy(game / "effects/License.txt", licenses / "Kenney-Particle-Pack.txt")
        for license_path in (game / "ui/res/fonts").glob("*LICENSE*"):
            shutil.copy(license_path, licenses)
        archive = Path(
            shutil.make_archive(
                str(args.export), "zip", args.export.parent, args.export.name
            )
        )
        with archive.open("rb") as stream:
            checksum = hashlib.file_digest(stream, "sha256").hexdigest()
        Path(str(archive) + ".sha256").write_text(
            f"{checksum}  {archive.name}\n", encoding="utf-8"
        )
    icon = compare_inventory_icon(
        native["checks"]["inventoryIcon"],
        next(x["iconBounds"] for x in web if x["page"] == "inventory"),
    )
    report = {
        "version": yio("version")["cli"],
        "components": components,
        "browser": web,
        **native,
        "inventoryIconPixels": icon,
        "compilerWarnings": {
            code: sum(d["code"] == code for d in warnings)
            for code in sorted(set(d["code"] for d in warnings))
        },
    }
    (out / "showcase.json").write_text(
        json.dumps(report, ensure_ascii=False, indent=2) + "\n", encoding="utf-8"
    )
    contact_sheets([x["page"] for x in native["pages"]])
    print("YIO_SHOWCASE_VERIFIED", len(names), "pages,", len(components), "components")
