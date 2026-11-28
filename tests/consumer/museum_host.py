"""Run the museum's public Godot host behaviors in a disposable game."""

import argparse
import json
import os
import shutil
import tempfile
from pathlib import Path
from urllib.request import urlopen
from xml.sax.saxutils import escape

from museum import REPO, run
from playwright.sync_api import sync_playwright


def browser_stage(game, cli, executable, out):
    def preview(*args):
        return json.loads(run([cli,"--root",game,"--json","preview",*args],game))
    base = preview("--serve","--port","0")["url"]
    try:
        with urlopen(base+"/api/workspace.json") as reply:
            package = next(p for p in json.load(reply)["packages"] if p["name"] == "museum")
        path = next(p["url"] for p in package["pages"] if p["name"] == "H01")
        with sync_playwright() as web:
            browser = web.chromium.launch(executable_path=executable)
            page = browser.new_page(viewport={"width":960,"height":540})
            page.goto(base+path,wait_until="networkidle")
            states = json.loads((out/"H01.json").read_bytes())["states"]
            for control, expected in zip(("stage-hit","switch-stage","stage-hit","switch-stage","switch-scene","switch-scene"),states):
                page.locator("#"+control).click()
                actual = page.locator("#stage-reading").inner_text()
                assert actual.split() == expected.split(), (actual, expected)
                source = page.locator("#native-slot").evaluate("(image) => image.decode().then(() => image.src)")
                assert source.endswith("neutral.png" if expected.endswith("0") else "section.png"), source
            browser.close()
    finally:
        preview("--stop")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("kit", "godot", "evidence"):
        parser.add_argument(name, type=lambda arg: Path(arg).resolve())
    parser.add_argument("specimen")
    parser.add_argument("--browser")
    parser.add_argument("--project", type=Path, default=REPO / "examples/museum")
    args = parser.parse_args()
    args.evidence.mkdir(exist_ok=True, parents=True)
    with tempfile.TemporaryDirectory(prefix="museum-host-") as tmp:
        game = Path(tmp) / "museum"
        shutil.copytree(args.project, game)
        for name in ("MuseumHostAudit.cs", f"{args.specimen}Audit.cs"):
            shutil.copyfile(REPO / "tests/consumer/museum" / name, game / name)
        cli = args.kit / ("yio.exe" if os.name == "nt" else "yio")
        run([cli,"--root",game,"init","--dotnet"], game)
        run([cli,"--root",game,"build"], game)
        feed = escape(str(args.godot.parent / "GodotSharp/Tools/nupkgs"))
        (game / "NuGet.Config").write_text(
            f'<configuration><packageSources><clear/><add key="Godot" value="{feed}"/></packageSources></configuration>')
        run(["dotnet","build","YioGame.csproj","-p:NuGetAudit=false","--nologo","-v:q"], game)
        run([args.godot,"--headless","--path",game,"--import","--frame-delay","1000"], game)
        output = run([args.godot,"--path",game,"--resolution","960x540","--",
                      "--host-audit",args.evidence], game)
        if "MUSEUM_HOST_OK" not in output:
            raise RuntimeError(output)
        if args.specimen == "H01":
            browser_stage(game, cli, args.browser, args.evidence)
        print(args.evidence / (args.specimen + ".json"))


if __name__ == "__main__":
    main()
