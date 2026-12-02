"""Compare standard Godot's next rendered frame with the recorded M2 drawing specimens."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import tempfile

from PIL import Image, ImageChops
from playwright.sync_api import sync_playwright

from godot_capture import run_godot
from museum import REPO, run
from museum_type import verify_ink
from paint_reference import measure_paint


CASES = ("paint", "type", "masks", "animation", "compositing", "shaders")
FIXTURE = Path(__file__).with_name("native_render")
BASELINE = REPO / "docs/evidence"


def prepare(cli, game):
    shutil.copytree(REPO / "examples/museum/ui", game / "ui")
    project = (REPO / "examples/native-p04/project.godot").read_text()
    (game / "project.godot").write_text(project.replace('res://p04.tscn', 'res://probe.tscn'))
    scene = (REPO / "examples/native-p04/p04.tscn").read_text()
    (game / "probe.tscn").write_text(scene.replace("p04.gd", "probe.gd").replace("res://yio/museum/P04.json", ""))
    shutil.copyfile(FIXTURE / "probe.gd", game / "probe.gd")
    shutil.copytree(REPO / "examples/museum/effects", game / "effects")
    package = game / "ui/museum"
    for page in FIXTURE.glob("*.html"):
        shutil.copyfile(page, package / page.name)
    paint = (REPO / "tests/consumer/managed/paint.html").read_text()
    paint = paint.replace("icons/", "../reference/")
    (package / "paint.html").write_text(paint)
    # A fresh package template starts with both mutations already present in its first full frame.
    (package / "paint-fresh.html").write_text(paint.replace('class="patch"', 'class="patch changed"')
                                             .replace('class="weight"', 'class="weight changed"'))
    for name in ("compass.png", "frame.png"):
        shutil.copyfile(REPO / "tests/consumer/assets" / name, game / "ui/reference" / name)
    Image.new("RGBA", (4, 4), (255, 0, 0, 255)).save(game / "ui/reference/red.png")
    for command in ("init", "build"):
        run([cli, "--root", game, command], game.parent)
    library = game / "yio_resources"
    generation = library / json.loads((library / "active.json").read_bytes())["root"]
    return hashlib.sha256((generation / "ui/museum.pkg.bin").read_bytes()).hexdigest()


def verify(case, frames, records):
    def frame(state):
        with Image.open(frames / (state + ".png")) as src:
            return src.convert("RGB")

    def box(state, name):
        x, y, w, h = records[state]["rects"][name]
        return tuple(map(round, (x, y, x + w, y + h)))

    samples = {}
    def check(state, name, offset, limits):
        x, y, *_ = box(state, name)
        px = (int(x + offset[0]), int(y + offset[1]))
        actual = frame(state).getpixel(px)
        lower, upper = (limits, limits) if isinstance(limits, str) else limits
        rgb = bytes(actual).hex()
        samples.setdefault(state, []).append({"element": name, "xy": px, "rgb": rgb})
        assert all(lo - 1 <= c <= hi + 1 for c, lo, hi in zip(actual, bytes.fromhex(lower), bytes.fromhex(upper))), (
            state, name, px, rgb, limits)

    if case == "paint":
        with Image.open(frames / "paint-browser.png") as ref:
            actual = frame("paint").crop((0, 0, 320, 180))
            samples["paint"] = measure_paint(ref.convert("RGB"), actual, 1)
        assert not ImageChops.difference(frame("paint"), frame("paint-fresh")).getbbox()
        uploads = lambda key: records[key]["counts"]["mesh_uploads"]
        assert uploads("paint-idle") == uploads("paint-initial")
        assert 0 < uploads("paint") - uploads("paint-idle") < uploads("paint-initial")
        with Image.open(frames / "opacity-browser.png") as ref:
            browser_half = ref.convert("RGB")
            for key in ("solid", "bitmap", "grad", "layered"):
                full = "7f007f" if key == "layered" else "ff0000"
                half = "3f003f" if key == "layered" else "7f0000"
                check("opacity-full", key, (20, 20), full)
                check("opacity-half", key, (20, 20), half)
                check("opacity-modulate", key, (20, 20), half)
                sample = samples["opacity-half"][-1]
                browser = browser_half.getpixel(tuple(sample["xy"]))
                sample["chromium_rgb"] = bytes(browser).hex()
                assert max(abs(c - b) for c, b in zip(bytes.fromhex(sample["rgb"]), browser)) <= 1, sample
        # Mid-frame opacity transition on an opaque gradient must fall strictly between full red and black.
        check("opacity-anim-mid", "grad-anim", (20, 20), ("600000", "a00000"))
    elif case == "type":
        report = json.loads((BASELINE / "m2-museum/T01.json").read_bytes())
        font = frame("font")
        masks = {}
        for check_op, reference in zip(report["expected"][0]["checks"], report["godot"]["observed"][0]):
            name = check_op["id"]
            if "ink" not in check_op:
                continue
            mask = font.crop(box("font", name)).convert("L").point(lambda p: 255 if p < 120 else 0)
            ink = mask.getbbox()
            assert ink and max(abs(i - j) for i, j in zip(ink, reference["inkBounds"])) <= 1, (name, ink, reference)
            masks[name] = mask.crop(ink)
            samples[name] = ink
        assert masks["fallback-symbol"].tobytes() == masks["direct-symbol"].tobytes()
        reading = box("font", "font-reading")
        assert ImageChops.difference(frame("font"), frame("glyph-update")).crop(reading).getbbox()
        assert not ImageChops.difference(frame("font"), frame("glyph-update")).crop(box("font", "direct-symbol")).getbbox()
        assert not ImageChops.difference(frame("font"), frame("glyph-restored")).getbbox()
        for state, name, line_height, expected in [
            ("wrap", "hard", 24, [True, False, True]), ("wrap", "soft", 24, [True, True]),
            ("wrap-wide", "soft", 24, [True]), ("rich", "passage", 32, [True] * 3),
            ("rich-wide", "passage", 32, [True]),
        ]:
            crop = frame(state).crop(box(state, name))
            mask = crop.convert("L").point(lambda p: 255 if p < 120 else 0)
            lines = [bool(mask.crop((0, y, crop.width, y + line_height)).getbbox())
                     for y in range(0, crop.height, line_height)]
            assert lines == expected, (state, name, lines, expected)
            samples[f"{state}/{name}"] = lines
            if name == "passage":
                colors = dict((c, n) for n, c in crop.getcolors(crop.width * crop.height))
                for color in ("345a9f", "67459b", "006344"):
                    assert colors.get(tuple(bytes.fromhex(color)), 0) >= 8, (state, color)
        report = json.loads((BASELINE / "m2-museum/T04.json").read_bytes())
        steps = report["expected"]
        readings = []
        for i, (step, baseline) in enumerate(zip(steps, report["godot"]["observed"], strict=True)):
            state = f"T04-{i}"
            rows = [{"id": p["id"], "inkRect": box(state, p["id"])} for p in step["checks"]]
            readings.append(rows)
            for probe, row, reference in zip(step["checks"], rows, baseline, strict=True):
                verify_ink(frames, "T04", i, probe, row, {"T04": readings}, {"T04": steps})
                assert max(abs(a - b) for a, b in zip(row["inkBounds"], reference["inkBounds"], strict=True)) <= 1, (
                    state, row, reference)
            samples[state] = rows
    elif case == "masks":
        report = json.loads((BASELINE / "m2-museum/P05.json").read_bytes())
        for index, step in enumerate(report["expected"]):
            for probe in step["checks"]:
                if "color" in probe:
                    state = "clip" if index < 2 else "shift" if index >= 11 else "polygon"
                    check(state, probe["id"], probe["at"], probe["color"])
    elif case == "animation":
        report = json.loads((BASELINE / "m2-museum/physical-followup/A04.json").read_bytes())
        states = ("original", "mid", "reversed", "gray", "faded", "nested", "chain")
        for state, step in zip(states, report["expected"], strict=True):
            for probe in step["checks"]:
                check(state, probe["id"], probe["at"], probe["color"])
                if state == "mid":
                    check("reverse-first", probe["id"], probe["at"], probe["color"])
    elif case == "compositing":
        assert len({records[s]["counts"]["mesh_uploads"] for s in ("ink-full", "ink-half", "ink-zero")}) == 1
        for name in ("gradient", "outline", "shadow", "glow"):
            region = box("ink-full", name)
            full = frame("ink-full").crop(region)
            assert full.getbbox(), name
            expected = full.point(lambda c: round(c * .5))
            delta = ImageChops.difference(expected, frame("ink-half").crop(region))
            error = max(hi for _, hi in delta.getextrema())
            assert error <= 2 and not frame("ink-zero").crop(region).getbbox(), (name, error)
            samples[name] = {"ink": full.getbbox(), "max_half_error": error}
        for direct, grouped in (("offset-direct", "offset-nested"), ("offset-direct-half", "offset-nested-half"),
                                ("offset-direct", "onscreen"), ("unsnapped-direct", "unsnapped-nested")):
            assert records[direct]["counts"]["groups"] == 0
            assert records[grouped]["visible_groups"] == records[grouped]["nonempty_groups"] == 2
            delta = ImageChops.difference(frame(direct), frame(grouped))
            error = max(hi for _, hi in delta.getextrema())
            assert error <= 2, (direct, grouped, delta.getbbox(), error)
            samples[grouped] = {"max_channel_error": error}
        assert records["offscreen"]["counts"]["groups"] == 2
        assert records["offscreen"]["visible_groups"] == records["offscreen"]["nonempty_groups"] == 0
        assert not frame("offscreen").getbbox()
        direct = frame("billboard-direct-texture")
        nested = frame("billboard-nested-texture")
        assert direct.getbbox() and records["billboard-nested"]["counts"]["groups"] == 2
        error = max(hi for _, hi in ImageChops.difference(direct, nested).getextrema())
        assert error <= 2 and not frame("billboard-nested").getbbox(), error
        assert records["billboard-released"]["counts"]["world_bindings"] == 0
        assert frame("billboard-released").getbbox()
        samples["billboard-nested"] = {"max_channel_error": error, "ink": direct.getbbox()}
    elif case == "shaders":
        ref = json.loads((BASELINE / "m2-host/H03.json").read_bytes())["godotShader"]
        points = ((60, 40), (24, 20), (1, 1))
        colors_a = {k: v["a"] for k, v in ref.items()}
        # Half-opacity ink and its 42% white highlight over the boards' #1f322d.
        colors_a["shader-alpha"] = ["75323c", "805d62", "1f322d"]
        for name, color in (("atlas-a", "38734d"), ("atlas-b", "66b6c9"), ("shown", "66b6c9"),
                            ("supplied", "ba65d3"), ("hidden", "1f322d"), ("shader-hidden", "1f322d"),
                            ("unmounted", "1f322d")):
            colors_a[name] = [color, color, "1f322d"]
        colors_a["shader-shown"] = colors_a["tinted"]
        colors_a["invalid-source"] = colors_a["tinted"]
        colors_a["remounted"] = colors_a["initial"]
        for state, colors in colors_a.items():
            for point, a, b in zip(points, colors, ref["initial"]["b"]):
                check(state, "a", point, a)
                check(state, "b", point, b)
            bound = 1 if state in ("released", "atlas-a", "atlas-b", "hidden", "shown", "unmounted") else 2
            counts = records[state]["counts"]
            assert counts["shader_bindings"] == bound, (state, counts)
        assert records["invalid-source"]["rejected"] and records["invalid-source"]["native_rejected"]
        assert records["supplied"]["view_size"] == [2, 2]
        for state, a_ref in (("group-shader", "initial"), ("group-tint", "tinted"), ("group-shown", "tinted")):
            assert records[state]["counts"]["groups"] > 0
            for key, style in (("a", a_ref), ("b", "initial")):
                for point, color in zip(points, ref[style][key]):
                    inverted = bytes(255 - c for c in bytes.fromhex(color)).hex()
                    check(state, key, point, inverted)
        counts = lambda state: records[state]["counts"]
        assert records["group-hidden"]["disabled"] and counts("group-hidden")["groups"] == 0
        assert records["closed"]["stopped"] and counts("before-switch")["groups"] > 0
        assert records["switched"]["callback"] == {"bindings": 0, "disabled": True, "retired": True}
        assert counts("switched")["shader_bindings"] == 0
        check("switched", "grad", (20, 20), "ff0000")
        for state, shader, world in (("native-over-shader", 0, 1), ("shader-over-native", 1, 0),
                                     ("native-content-freed", 0, 0)):
            assert (counts(state)["shader_bindings"], counts(state)["world_bindings"]) == (shader, world)
        check("native-over-shader", "a", (76, 48), "37976f")
        check("shader-over-native", "a", (60, 40), "e3836e")
        assert records["shader-over-native"]["freed"]
        check("native-content-freed", "a", (60, 40), "38734d")
        for state in ("native-retry-old-released", "native-retry-scene-ready"):
            assert records[state]["ownership"] == [True, True, True, True], (state, records[state])
            assert counts(state)["world_bindings"] == 1
            check(state, "a", (76, 48), "37976f")
        assert counts("initial")["mesh_uploads"] == counts("tinted")["mesh_uploads"]
        assert counts("atlas-b")["atlas_evictions"] > counts("atlas-a")["atlas_evictions"]
        assert counts("shown")["atlas_loads"] > counts("hidden")["atlas_loads"]
        assert [counts(s)["atlas_pages"] for s in ("atlas-b", "hidden", "shown")] == [1, 0, 1]
        assert counts("unmounted")["items"] < counts("remounted")["items"]
        assert counts("unmounted")["materials"] < counts("remounted")["materials"]
        for key in ("items", "groups", "glyph_pages", "materials", "atlas_pages", "shader_bindings"):
            assert counts("closed")[key] == 0, (key, counts("closed"))
    return samples


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for arg in ("kit", "godot", "output"):
        parser.add_argument(arg, type=lambda s: Path(s).resolve())
    parser.add_argument("--case", action="append", choices=CASES)
    parser.add_argument("--browser", help="Chromium executable (uses the Playwright installation by default)")
    args = parser.parse_args()
    cases = args.case or CASES
    cli = args.kit / ("yio.exe" if os.name == "nt" else "yio")
    out = args.output
    out.mkdir(parents=True, exist_ok=True)
    version = run([args.godot, "--headless", "--version"], REPO).strip()
    pinned = (REPO / ".godot-version").read_text().strip()
    assert version.startswith(f"{pinned}.stable.") and "mono" not in version, version
    with tempfile.TemporaryDirectory(prefix="yio-native-render-") as temp:
        game = Path(temp) / "game"
        game.mkdir()
        package_hash = prepare(cli, game)
        browser_version = None
        if "paint" in cases:
            preview = json.loads(run([cli, "--root", game, "--json", "preview", "museum/paint"], game.parent))
            opacity_preview = json.loads(run([cli, "--root", game, "--json", "preview", "museum/opacity"], game.parent))
            with sync_playwright() as pw:
                browser = pw.chromium.launch(executable_path=args.browser, headless=True)
                browser_version = browser.version
                page = browser.new_page(viewport={"width": 960, "height": 640})
                page.goto(Path(preview["path"]).as_uri(), wait_until="networkidle")
                for node in ("#patch", "#weight"):
                    page.locator(node).evaluate("el => el.classList.add('changed')")
                page.screenshot(path=out / "paint-browser.png", clip={"x": 0, "y": 0, "width": 320, "height": 180})
                page.goto(Path(opacity_preview["path"]).as_uri(), wait_until="networkidle")
                for node in ("#solid", "#bitmap", "#grad", "#layered"):
                    page.locator(node).evaluate("el => el.classList.add('half')")
                page.screenshot(path=out / "opacity-browser.png", clip={"x": 0, "y": 0, "width": 320, "height": 120})
                browser.close()
        log = run_godot([args.godot, "--path", game, "--resolution", "960x640", "--fixed-fps", "60",
                         "--audio-driver", "Dummy", "--log-file", out / "godot.log", "--quit-after", "1200",
                         "--", out, *cases], game.parent, timeout=360)
    raw = next((line[11:] for line in log.splitlines() if line.startswith("YIO_RENDER ")), None)
    if raw is None or "SCRIPT ERROR" in log or "SHADER ERROR" in log or "ERROR:" in log:
        raise RuntimeError(log)
    records = json.loads(raw)
    report = {"godot": version, "chromium": browser_version, "package_sha256": package_hash,
              "viewport": [960, 640], "frames": records}
    report["samples"] = {name: verify(name, out, records) for name in cases}
    (out / "render.json").write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print("YIO_NATIVE_RENDER_OK", *cases, out / "render.json")


if __name__ == "__main__":
    main()
