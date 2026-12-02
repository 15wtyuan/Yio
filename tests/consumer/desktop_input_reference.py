"""Compare a desktop_input.py recording with the museum's Chromium preview."""

import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
from urllib.request import urlopen

from playwright.sync_api import sync_playwright

REPO = Path(__file__).resolve().parents[2]


def text_state(field):
    # DOM offsets count UTF-16 code units. The shared stage exposes UTF-8 byte offsets.
    return field.evaluate("""e => {
        const bytes = end => new TextEncoder().encode(e.value.slice(0, end)).length;
        return {value: e.value, selection: [bytes(e.selectionStart), bytes(e.selectionEnd)],
                focus: document.activeElement === e};
    }""")


def observe(page, urls):
    observed = {}

    def record(label, node, actual):
        observed[label] = {"node": node, "state": actual}

    def drag(node, coordinates):
        box = node.bounding_box()
        for index, (x, y) in enumerate(coordinates):
            ime.send("Input.dispatchTouchEvent", {
                "type": "touchStart" if index == 0 else "touchMove",
                "touchPoints": [{"x": box["x"] + x, "y": box["y"] + y, "id": 5}],
            })
            page.wait_for_timeout(100)
        ime.send("Input.dispatchTouchEvent", {"type": "touchEnd", "touchPoints": []})

    page.goto(urls["I02"])
    ime = page.context.new_cdp_session(page)
    for name, seed, end in [("limited", "A中", 2), ("sample", "A中\néB", 4)]:
        field = page.locator("#" + name)
        field.fill(seed)
        field.evaluate("(e, end) => e.setSelectionRange(1, end)", end)
        field.press("Control+c")
        copied = page.evaluate("navigator.clipboard.readText()")
        # Windows CF_UNICODETEXT represents a textarea newline as CRLF.
        assert copied.replace("\r\n", "\n") == seed[1:end], (name, copied)
        record(name + "-copy", name, text_state(field))
        field.press("Control+x")
        record(name + "-cut", name, text_state(field))
        field.press("Control+v")
        record(name + "-paste", name, text_state(field))
        field.evaluate("(e, end) => e.setSelectionRange(1, end)", end)
        ime.send("Input.imeSetComposition", {"text": "ni", "selectionStart": 2, "selectionEnd": 2})
        ime.send("Input.insertText", {"text": "你"})
        record(name + "-wm-char-commit", name, text_state(field))
        field.fill(seed)
        field.evaluate("(e, end) => e.setSelectionRange(1, end)", end)
        field.press("Enter")
        record(name + "-enter", name, text_state(field))

    page.goto(urls["L05"], wait_until="networkidle")
    page.locator("#rail").hover()
    hover_events = page.evaluate_handle("""() => {
        const events = [];
        const tip = document.getElementById("snap-offset");
        for (const id of ["sample", "short", "long"]) {
            const port = document.getElementById(id);
            for (const gesture of ["enter", "leave"]) {
                port.addEventListener("pointer" + gesture, e => {
                    events.push([id, gesture, e.target === port]);
                    if (gesture === "enter") tip.textContent = id;
                });
            }
        }
        return events;
    }""")
    for field in ("short", "long", "rail"):
        page.locator("#" + field).hover()
        observed["L05-hover-" + field] = {
            "events": hover_events.evaluate("events => events.splice(0)"),
            "hoverTip": page.locator("#snap-offset").text_content(),
        }
    long = page.locator("#long")
    scroll = "e => [e.scrollLeft, e.scrollTop]"
    long.hover()
    long.evaluate("e => e.addEventListener('wheel', () => e.dataset.wheelSeen = '1', {once: true, passive: true})")
    page.mouse.wheel(100, 0)
    page.wait_for_function("document.querySelector('#long').dataset.wheelSeen === '1'")
    record("L05-block-horizontal", "long", {"scroll": long.evaluate(scroll)})
    long.hover()
    page.mouse.wheel(0, 100)
    page.wait_for_function("() => {const e = document.querySelector('#long'); return e.scrollTop > 0 && e.scrollTop === e.scrollHeight - e.clientHeight}")
    record("L05-wheel", "long", {"scroll": long.evaluate(scroll)})
    short = page.locator("#short")
    drag(short, [(160, 44), (110, 44), (50, 44)])
    record("L05-block-horizontal-drag", "short", {"scroll": short.evaluate(scroll)})
    rail = page.locator("#rail")
    drag(rail, [(165, 25), (110, 25), (60, 25), (10, 25)])
    page.wait_for_function("document.querySelector('#rail').scrollLeft === 180")
    page.wait_for_function("document.querySelector('#snap-page').textContent.includes('2 / 3')")
    index = int(page.locator("#snap-page").text_content().split()[1]) - 1
    record("L05-drag-rail", "rail", {"scroll": rail.evaluate(scroll), "page": index})

    page.goto(urls["I07"], wait_until="networkidle")
    page.wait_for_function("document.documentElement.dataset.museumNavigationReady === 'true'")
    page.locator("#launch").click()
    page.wait_for_function("document.activeElement.id === 'cancel'")
    record("I07-open", "cancel", {"focus": page.locator("#cancel").evaluate("e => e === document.activeElement")})
    page.keyboard.press("Escape")
    page.wait_for_function("document.activeElement.id === 'launch'")
    record("I07-close", "launch", {"focus": page.locator("#launch").evaluate("e => e === document.activeElement")})
    return observed


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("kit", type=Path)
    parser.add_argument("recording", type=Path)
    parser.add_argument("--browser")
    args = parser.parse_args()
    cli = args.kit.resolve() / ("yio.exe" if os.name == "nt" else "yio")
    with tempfile.TemporaryDirectory(prefix="yio-input-preview-") as scratch:
        game = Path(scratch) / "game"
        shutil.copytree(REPO / "examples/museum/ui", game / "ui")
        (game / "project.godot").write_text("config_version=5\n", encoding="utf-8")

        def yio(*cmd):
            return json.loads(subprocess.check_output([cli, "--root", game, "--json", *cmd], cwd=scratch))

        yio("init")
        base = yio("preview", "--serve", "--port", "0")["url"]
        try:
            with urlopen(base + "/api/workspace.json", timeout=8) as response:
                museum = next(p for p in json.load(response)["packages"] if p["name"] == "museum")
            urls = {page["name"]: base + page["url"] for page in museum["pages"]}
            with sync_playwright() as web:
                browser = web.chromium.launch(executable_path=args.browser, headless=True)
                page = browser.new_page(viewport={"width": 960, "height": 640}, has_touch=True,
                                        permissions=["clipboard-read", "clipboard-write"])
                result = {"chromium": browser.version, "observed": observe(page, urls)}
                browser.close()
        finally:
            yio("preview", "--stop")
    path = args.recording.with_name("chromium.json")
    path.write_text(json.dumps(result, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    desktop = json.loads(args.recording.read_text(encoding="utf-8"))
    for label, record in result["observed"].items():
        if "events" in record:
            events = [e for e in desktop[label]["events"] if e[1] in ("enter", "leave")]
            assert events == record["events"], (label, record, events)
            assert desktop[label]["hoverTip"] == record["hoverTip"], (label, record, desktop[label])
            continue
        host = desktop[label]["fields"][record["node"]]
        assert record["state"] == {k: host[k] for k in record["state"]}, (label, record, host)
    print("Matched desktop input checkpoints.", path)


if __name__ == "__main__":
    main()
