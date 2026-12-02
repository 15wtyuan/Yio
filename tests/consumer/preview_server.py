"""Exercise the distributed preview server with a copy of the managed cards fixture."""
import argparse
import json
import shutil
import subprocess
import tempfile
from pathlib import Path

from playwright.sync_api import sync_playwright


def run(cli, game, browser_path, output):
    def command(*args):
        result = subprocess.run([cli, "--json", "--root", game, *args],
                                capture_output=True, encoding="utf-8", timeout=20)
        assert result.returncode == 0, (result.stdout, result.stderr)
        return json.loads(result.stdout)

    ui = game / "ui"
    (ui / "waiting.html").write_text('<style>[role=listitem]{height:20px}</style><div role="list" data-fill="2"><div role="listitem">Sample</div></div>', encoding="utf-8")
    badge = ui / "components/small-badge.html"
    badge.write_text('<style>[role=listitem]{height:12px}</style><div class="badge" role="list" data-fill="items"><div role="listitem">Sample</div></div>', encoding="utf-8")
    # cards -> item-card -> small-badge. Only scripts beside the consuming page can run.
    (badge.parent / "small-badge.preview.js").write_text("throw Error('component-side mock ran')", encoding="utf-8")
    def warnings(*args):
        return [d for d in command(*args)["diagnostics"] if d["code"] == "PreviewDataFillWithoutSim"]

    for args in [("check",), ("build",), ("check", "cards"), ("build", "cards"), ("preview", "cards")]:
        assert any(d["file"] == "components/small-badge.html" and "cards.preview.js" in d["message"]
                   for d in warnings(*args)), args
    scripts = ui / "preview"
    (scripts / "pages").mkdir(parents=True)
    (scripts / "pages/cards.js").write_text("""
        document.querySelector('#first').addEventListener('click', e => {
            e.currentTarget.classList.toggle('hot');
            document.querySelector('#progress').setAttribute('aria-valuenow', '75');
        });
        document.body.dataset.pageMock = 'ready';
    """, encoding="utf-8")
    assert not warnings("check", "cards") and warnings("check", "waiting")
    (scripts / "main.js").write_text("document.body.dataset.packageMock = 'ready';", encoding="utf-8")
    (ui / "cards.preview.js").write_text("document.body.dataset.order = document.body.dataset.packageMock + '/' + document.body.dataset.pageMock;", encoding="utf-8")
    assert not warnings("check")
    file = Path(command("preview", "cards")["path"]).as_uri()
    first = command("preview", "--serve", "--port", "0", "--idle-timeout", "60")
    try:
        second = command("preview", "--serve")
        assert second["reused"] and second["pid"] == first["pid"]
        with sync_playwright() as play:
            browser = play.chromium.launch(executable_path=browser_path)
            page = browser.new_page(viewport={"width": 1136, "height": 720})
            failures = []
            page.on("pageerror", lambda exc: failures.append(str(exc)))
            page.goto(file)
            page.locator('body[data-order="ready/ready"]').wait_for()
            assert page.locator("item-card small-badge").count() == 3
            page.goto(first["url"] + "/#/main/main")
            page.locator('[data-key="main/cards"]').click()
            frame = page.frame_locator("#frame")
            frame.locator('body[data-order="ready/ready"]').wait_for()
            assert frame.locator("item-card small-badge").count() == 3
            assert frame.locator("img").evaluate_all("imgs => imgs.every(i=>i.naturalWidth>0)")
            assert frame.locator("body").evaluate("async e => (await document.fonts.load('14px Interface')).length > 0")
            part = frame.locator("#first [part=title]")
            color = "e => getComputedStyle(e).color"
            assert part.evaluate(color) == "rgb(224, 161, 73)"
            frame.locator("#first").click()
            assert part.evaluate(color) == frame.locator("#second [part=title]").evaluate(color)
            assert frame.locator("#fill").evaluate("e => e.offsetWidth") == 75
            page.select_option("#preset", "iphone-14")
            page.check("#safe-area")
            assert page.locator("#safe-top.has").is_visible()
            dims = {}
            for mode in ("letterbox", "fit-width", "fit-height"):
                page.select_option("#match", mode)
                dims[mode] = frame.locator("html").evaluate("""e=>[innerWidth, innerHeight,
                    parseFloat(e.style.getPropertyValue('--yio-safe-top'))]""")
            assert dims["letterbox"] == [320, 180, 0]
            assert dims["fit-width"][1] > 600 and dims["fit-width"][2] > 0
            assert dims["fit-height"][0] < 100 and dims["fit-height"][2] > 0
            page.fill("#custom-w", "640")
            page.fill("#custom-h", "360")
            page.click("#custom-go")
            assert page.locator("#device-scale").evaluate("e=>e.offsetWidth") == 640
            page.select_option("#match", "letterbox")
            if output:
                output.parent.mkdir(parents=True, exist_ok=True)
                page.screenshot(path=str(output))
            page.locator('[data-key="main/waiting"]').click()
            frame.locator('body[data-package-mock="ready"]').wait_for()
            assert frame.locator('[data-page-mock]').count() == 0
            assert not failures, failures
            browser.close()
    finally:
        assert command("preview", "--stop")["stopped"]
    restarted = command("preview", "--serve", "--port", "0")
    try:
        assert not restarted["reused"] and restarted["pid"] != first["pid"]
    finally:
        command("preview", "--stop")
    print("YIO_PREVIEW_SERVER_OK", json.dumps(dims))


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("cli", type=Path)
    parser.add_argument("game", type=Path)
    parser.add_argument("--browser")
    parser.add_argument("--image", type=Path)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="yio-preview-") as directory:
        game = Path(directory)
        shutil.copytree(args.game, game, dirs_exist_ok=True, ignore=shutil.ignore_patterns(
            ".godot", "obj", "*.log"))
        run(args.cli.resolve(), game, args.browser, args.image)
