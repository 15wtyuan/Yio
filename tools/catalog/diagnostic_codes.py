"""Exercise the museum's registered diagnostic codes through the packaged CLI."""

import argparse
import json
import shutil
import subprocess
import tempfile
from pathlib import Path

from check import ROOT, diagnostic_inventory
from diagnostics import digest
from diagnostic_page import museum_page


def fixtures():
    pages = {
        "FenceUnknownTag": "<video></video>",
        "FenceUnknownAttr": '<div arbitrary="x"></div>',
        "FenceUnknownCssProp": '<div style="grid-area:top"></div>',
        "FenceBadCssValue": '<div style="background-size:stretch"></div>',
        "FenceBadAttrValue": '<input type="password">',
        "DuplicateId": '<div><span id="a">1</span><span id="a">2</span></div>',
        "UnclosedTag": "<div><span>text</div>",
        "InvalidContentModel": "<span><div>text</div></span>",
        "InvalidAriaRelation": '<div aria-controls="absent"></div>',
        "TokenizerError": '<div title="unfinished',
        "FenceInlineElementInBlockContext": "<div><button>OK</button></div>",
        "FenceMixedInlineBlock": "<div>inline<div>block</div></div>",
        "FenceSlotInInlineContext": '<div><span><slot name="title"></slot></span></div>',
        "FenceBorderWithoutStyle": '<div style="border-width:2px;border-color:#ff0000"></div>',
        "FenceCustomPropCycle": '<div style="--a:var(--b);--b:var(--a);color:var(--a,red)"></div>',
        "FenceControlWithoutCss": '<div role="slider"><div data-slot="thumb"></div></div>',
        "FenceControlChildWithoutCss": '<style>.meter {width:100px}</style><div role="progressbar" class="meter"><div data-slot="fill"></div></div>',
        "FenceControlStructureCss": '<div role="combobox"><span data-slot="value">A</span><div role="listbox"><div role="option">A</div></div></div>',
        "FenceMissingControlChild": '<div role="list"></div>',
        "FenceUnknownRole": '<div role="unknown"></div>',
        "FenceStylesheetNotFound": '<link rel="stylesheet" href="absent.css"><div></div>',
        "FenceDisplayInline": '<div style="display:inline">x</div>',
        "FenceLayoutTransitionEndpoint": '<style>.tile {width:auto;transition:width 1s} .tile.wide {width:100px}</style><div class="tile"></div>',
        "FenceTransitionUnsupportedProp": '<div style="transition:margin-left 1s"></div>',
        "FenceInlineSizing": '<style>.dot {width:10px;height:10px}</style><div>hi <span class="dot"></span></div>',
        "FenceSliderThumbPositioned": '<style>.slider {width:100px} .thumb {position:absolute;left:20px}</style><div role="slider" class="slider"><div class="thumb" data-slot="thumb"></div></div>',
        "FenceTabpanelHiddenByAuthor": '<div role="tabpanel" style="display:none"></div>',
        "FenceLinkHrefRequired": "<div>Read <a>link</a></div>",
        "FenceLinkOutsideRich": '<div style="display:flex"><a href="shop">link</a></div>',
        "FenceBreakOutsideRich": '<div style="display:flex"><br></div>',
        "FenceLinkInvalidChild": '<div>see <a href="shop"><img src="missing.png"></a></div>',
        "FenceZIndexOnStatic": '<div><div style="z-index:2"></div></div>',
        "FenceMixedPaintOrder": '<div><div></div><div style="position:absolute"></div></div>',
        "FenceClipPathScrollCombo": '<div style="overflow:scroll;clip-path:circle(40%)"></div>',
        "FenceClipChainTooDeep": '<div style="overflow:hidden">' * 6 + "x" + "</div>" * 6,
        "FenceSnapNoEffect": '<div style="scroll-snap-type:y mandatory"></div>',
        "PreviewDataFillWithoutSim": '<style>.rows {display:flex} .row {height:18px}</style><div role="list" class="rows" data-fill="2"><template><div role="listitem" class="row">A</div></template></div>',
    }
    for code, page in pages.items():
        yield code, {"main.html": page}, {}, {}

    card = "components/field-card.html"
    keys = '<style>@keyframes pulse { to {opacity:0} }</style>'
    for code, page, components in [
        ("UnregisteredCustomElement", "<field-card></field-card>", {card:"<div>\n  <missing-widget></missing-widget>\n</div>"}),
        ("FencePageRuleProjectedOnly", '<style>.projected {width:10px}</style><field-card><div class="projected" slot="cost"></div></field-card>', {card:'<div><slot name="cost"></slot></div>'}),
        ("FenceComponentRuleOutOfScope", '<div class="foreign"><field-card></field-card></div>', {card:'<style>.foreign {width:16px}</style><div class="own"></div>'}),
        ("ComponentNameRequiresHyphen", "<div></div>", {"components/card.html":"<div></div>"}),
        ("ComponentMultipleRoots", "<div></div>", {card:"<div></div><div></div>"}),
        ("DuplicateComponentName", "<div></div>", {card:"<div></div>","other/components/field-card.html":"<div></div>"}),
        ("ComponentKeyframesNameCollision", keys + "<field-card></field-card>", {card:keys.replace("opacity:0","opacity:0.5") + "<div></div>"}),
        ("PackError", "<field-card></field-card>", {card:'<div><slot name="same"></slot><slot name="same"></slot></div>'}),
    ]:
        settings = {"packages":[{"name":"main", "dirs":[".", "other"], "html":[]}]} if code == "DuplicateComponentName" else {}
        yield code, {"main.html":page, **components}, settings, {}

    atlas = {"name":"icons", "standalone":True, "dirs":["icons"], "max_size":32, "padding":1}
    icon = {"icons/a.png":"tests/consumer/assets/moss.png"}
    for code, resources, files, page in [
        ("AtlasImageOverflow", {"atlases":[dict(atlas, max_size=8)]}, icon, "<div></div>"),
        ("SpriteAtlasConflict", {"atlases":[atlas, dict(atlas, name="overlap")]}, icon, "<div></div>"),
        ("FontFileMissing", {"fonts":[{"family":"Missing","file":"fonts/absent.ttf","default":True}]}, {}, "<div></div>"),
        ("ConfigInvalid", {"atlases":[dict(atlas, dirs=["absent"])]}, {}, "<div></div>"),
        ("SpriteMissingFromAtlas", {"atlases":[atlas]}, icon, '<div><img src="icons/absent.png"></div>'),
    ]:
        yield code, {"main.html":page}, resources, files


def run(cli, game, command):
    result = subprocess.run([cli, "--json", "--root", game, command], capture_output=True)
    return result.returncode, json.loads(result.stdout)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cli", type=lambda p: Path(p).resolve())
    parser.add_argument("evidence", type=Path)
    parser.add_argument("--write-museum", action="store_true", help="Update the museum's diagnostic cards from this run.")
    args = parser.parse_args()
    registered = {name for _, name in diagnostic_inventory()}
    warnings = {"FenceBorderWithoutStyle", "FenceCustomPropCycle", "FenceDisplayInline", "FenceInlineSizing",
                "FenceSliderThumbPositioned", "FenceMixedPaintOrder", "FenceSnapNoEffect", "PreviewDataFillWithoutSim",
                "FencePageRuleProjectedOnly", "FenceComponentRuleOutOfScope", "ComponentKeyframesNameCollision"}
    observed = {}
    problems = []
    with tempfile.TemporaryDirectory(prefix="yio-diagnostic-codes-") as scratch:
        for code, pages, settings, assets in fixtures():
            game = Path(scratch) / code
            game.mkdir()
            (game / "project.godot").write_text("config_version=5\n", encoding="utf-8")
            assert run(args.cli, game, "init")[0] == 0
            ui = game / "ui"
            config = ui / "yio.workspace.json"
            manifest = json.loads(config.read_bytes())
            manifest.update(settings)
            config.write_text(json.dumps(manifest), encoding="utf-8")
            for name, html in pages.items():
                (ui / name).parent.mkdir(parents=True, exist_ok=True)
                (ui / name).write_text(html, encoding="utf-8")
            for name, source in assets.items():
                (ui / name).parent.mkdir(parents=True, exist_ok=True)
                shutil.copyfile(ROOT / source, ui / name)
            entry = {"files":pages, "manifest_overrides":settings, "assets":assets, "commands":{}}
            for command in ("check", "build"):
                rc, data = run(args.cli, game, command)
                diagnostics = data.get("diagnostics", [])
                matched = [d for d in diagnostics if d["code"] == code]
                entry["commands"][command] = {"exit":rc, "matched":matched}
                severity, expected_exit = ("warning", 0) if code in warnings else ("error", 1)
                if rc != expected_exit or not matched or any(d["severity"] != severity or not d["file"]
                        or d["line"] < 1 or d["column"] < 1 for d in matched):
                    problems.append((code, command, rc, [(d["code"], d["severity"]) for d in diagnostics]))
            observed[code] = entry
    if registered != observed.keys():
        problems.append(("inventory mismatch", sorted(registered ^ observed.keys())))
    args.evidence.mkdir(parents=True, exist_ok=True)
    report = {"specimen":"E01", "cli_sha256":digest(args.cli), "cases":observed}
    (args.evidence / "E01-codes.json").write_text(json.dumps(report, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    if problems:
        raise SystemExit("\n".join(str(item) for item in problems))
    page = ROOT / "examples/museum/ui/museum/E01_codes.html"
    rendered = museum_page(observed)
    if args.write_museum:
        page.write_text(rendered, encoding="utf-8")
    elif page.read_text(encoding="utf-8") != rendered:
        raise SystemExit("The diagnostic cards changed. Rerun with --write-museum and review the differences.")
    print(f"E01 checked {len(observed)} registered diagnostics")


if __name__ == "__main__":
    main()
