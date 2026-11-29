"""Build the E01 fixtures in a disposable game and verify the last good package survives."""

import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import tempfile


def fixtures():
    yield "structure", "unknown tag", "<video></video>", "<video>"
    yield "structure", "duplicate id", '<div id="sample"></div><div id="sample"></div>', 'ID "sample"'
    yield "structure", "phrasing child", "<span><div></div></span>", "cannot appear inside"
    yield "layout", "button without flex parent", "<div><button>OK</button></div>", "directly inside a block"
    yield "keyframe", "legacy moving gradient", (
        "<style>@keyframes shine { from { background-position:0px 0px; } "
        "to { background-position:80px 0px; } }</style><div></div>"
    ), "background-position"
    properties = [
        ("background-size", "stretch", "100% 100%"),
        ("object-fit", "scale-down", "object-fit"),
        ("overflow-x", "hidden auto", "overflow-x"),
        ("box-sizing", "padding-box", "box-sizing"),
        ("text-wrap", "normal", "text-wrap"),
        ("text-overflow", "fade", "text-overflow"),
        ("-webkit-text-stroke", "3 #ffffff", "-webkit-text-stroke"),
        ("transition", "margin-left 200ms", "margin-left"),
    ]
    for name in ("background-clip", "-webkit-background-clip"):
        for area in ("padding-box", "content-box"):
            properties.append((name, area, area))
    properties.extend(("resize", value, "resize") for value in ("both", "vertical", "horizontal"))
    for style in ("dotted", "double"):
        properties.append(("border-style", style, style))
        properties.extend((prop, f"4px {style} #80b6a0", style)
                          for prop in ("border", "border-top", "border-right", "border-bottom", "border-left"))
    for decl in ("filter: grayscale(1)", "border-radius: 4px", "opacity: var(--alpha, .5)"):
        yield "keyframe", decl, f"<style>@keyframes trace {{ to {{ {decl} }} }}</style><div></div>", decl.split(":")[0]
    for name, markup in [
        ("aria-modal", '<div role="dialog" aria-modal="maybe"></div>'),
        ("data-open-dialog", '<button data-open-dialog="missing">Open</button>'),
        ("data-close-dialog", '<button data-close-dialog>Close</button>'),
    ]:
        yield "dialog", name, markup, name
    for selector, hint in ((".a + .b", "combinator"), (".a ~ .b", "combinator"),
                           ("[class^=panel]", "attribute operator"), (".a:checked", ":checked")):
        yield "selector", selector, f"<style>{selector} {{ color:#ffffff }}</style><div></div>", hint
    yield "clip", "scroll with shape", '<div style="overflow:auto;clip-path:circle(50%)"></div>', "clip-path"
    yield "clip", "five clippers", '<div style="overflow:hidden">' * 5 + '</div>' * 5, "clip chain"
    polygon = ",".join(f"{i}% {i}%" for i in range(17))
    yield "clip", "17 polygon vertices", f'<div style="clip-path:polygon({polygon})"></div>', "clip-path"
    for prop, value, message in properties:
        decl = f"{prop}: {value}"
        for form, body in (
            ("inline", f'<div class="panel" style="{decl}"></div>'),
            ("rule", f'<style>.panel {{ {decl} }}</style>\n<div class="panel"></div>'),
            ("state", f'<style>.panel:hover {{ {decl} }}</style>\n<div class="panel"></div>'),
        ):
            yield form, decl, body, message
    yield "stylesheet", "background-size: stretch", ".panel { background-size: stretch }", "100% 100%"
    yield "component", "border: 2px double #ffffff", '<div style="border:2px double #ffffff"></div>', "double"


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cli", type=lambda p: Path(p).resolve())
    parser.add_argument("evidence", type=Path)
    args = parser.parse_args()
    results = []
    with tempfile.TemporaryDirectory(prefix="yio-e01-") as temp:
        game = Path(temp)
        (game / "project.godot").write_text("config_version=5\n", encoding="utf-8")

        def run(cmd, succeeds):
            proc = subprocess.run([args.cli, "--root", game, "--json", cmd],
                                  capture_output=True, timeout=45, check=False)
            if (proc.returncode == 0) != succeeds:
                raise AssertionError(f"{cmd} exited {proc.returncode}: {proc.stdout.decode('utf-8')}")
            return json.loads(proc.stdout)

        run("init", True)
        page = game / "ui/main.html"
        page.write_text('<div style="width:72px;height:72px;background-color:#80b6a0"></div>', encoding="utf-8")
        active = Path(run("build", True)["path"])
        package, = active.parent.rglob("*.pkg.bin")
        previous = (digest(active), digest(package))
        for form, decl, markup, hint in fixtures():
            source = page
            if form == "stylesheet":
                source = page.with_name("invalid.css")
                page.write_text('<link rel="stylesheet" href="invalid.css"><div class="panel"></div>', encoding="utf-8")
            elif form == "component":
                source = page.parent / "components" / "invalid-panel.html"
                source.parent.mkdir(exist_ok=True)
                page.write_text("<invalid-panel></invalid-panel>", encoding="utf-8")
            source.write_text("\n" + markup, encoding="utf-8")
            observed = {}
            for command in ("check", "build"):
                try:
                    diagnostics = run(command, False)["diagnostics"]
                except AssertionError as error:
                    raise AssertionError(f"{form} [{decl}]: {error}") from error
                matches = [d for d in diagnostics if d["severity"] == "error" and hint in d["message"]
                           and Path(d["file"]).name == source.name and d["line"] == 2 and d["column"] >= 1]
                if not matches:
                    raise AssertionError((command, form, decl, diagnostics))
                observed[command] = matches[0]
            if (digest(active), digest(package)) != previous:
                raise AssertionError(f"failed build published a new generation for {form} {decl}")
            results.append(dict(form=form, declaration=decl, observed=observed))
            if source != page:
                source.unlink()
        page.write_text("\n<style>.swatch { --a:var(--b); --b:var(--a); color:var(--a,blue); }</style><div class='swatch'>x</div>", encoding="utf-8")
        cycle = run("check", True)["diagnostics"]
        if not any(d["code"] == "FenceCustomPropCycle" and d["severity"] == "warning"
                   and Path(d["file"]).name == "main.html" and d["line"] == 2 and d["column"] > 0 for d in cycle):
            raise AssertionError(("static variable cycle", cycle))
        run("build", True)
    args.evidence.mkdir(parents=True, exist_ok=True)
    report = dict(specimen="E01", cli_sha256=digest(args.cli), accepted_package_sha256=previous[1], cycle_diagnostics=cycle, cases=results)
    (args.evidence / "E01.json").write_text(json.dumps(report, ensure_ascii=False, indent=2)+"\n", encoding="utf-8")
    print(f"E01 passed {len(results)} rejected fixtures through check and build")


if __name__ == "__main__":
    main()
