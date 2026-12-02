"""Send the same legal and illegal pages through every entry point and keep what each concluded.

One page has five entry points: `check` (whole workspace), `check main`, `build main`, `build` (whole
workspace) and `preview main`. The cases reuse what the M2 drivers already exercise (accepted.py and
diagnostics.py) and add five families: a single-line border radius, combined styles, rules that only a
runtime class change reaches, invalid longhands and shorthands, and checks that belong to the whole
workspace. Every case names where its expectation comes from and where its declaration sits, and runs
alone in one disposable game after the same known-good build, so a failed build can be compared with
the build output that was there before it.

report.json keeps the exit code, diagnostics and build path of each entry; summary.md counts them and
lists what differs from the expectation. A case of kind "ruling" is standard CSS whose place in the
fence the documents leave open: its outcome is recorded and not counted as a deviation.

`--browser` measures the first screen in both previews with headless Chromium. `--godot` loads built
pages in the pinned standard Godot; every launch, headless included, runs on a private desktop. The
exit code is 1 when a case differs from the promise or a stage that was asked for measured a problem,
and 2 when the run could not finish, a stage that was asked for included. A run the CLI ends with
any status but 0, 1 or 2 is a crash: it is counted apart and never as a page the fence stopped.
"""

import argparse
import hashlib
import importlib.util
import json
import math
import os
import re
import shutil
import subprocess
import sys
import tempfile
import traceback
from collections import Counter
from pathlib import Path

from accepted import cases as accepted_declarations, fixture as accepted_fixture
from check import ROOT
from diagnostics import fixtures as rejected_fixtures
from first_screen import geometry_problems, pixel_problems, swatch_pixels

sys.path.insert(0, str(ROOT / "tests/consumer"))
from godot_capture import run_godot

ENTRIES = (("check", ("check",)), ("check main", ("check", "main")), ("build main", ("build", "main")),
           ("build", ("build",)), ("preview main", ("preview", "main")))
NAMES = tuple(name for name, _ in ENTRIES)
REUSED = ("accepted", "rejected")
FAMILIES = {"radius": "单行圆角", "combined": "组合样式", "class": "运行时切类", "values": "长写与简写",
            "workspace": "工作区级校验", "accepted": "M2 正例", "rejected": "M2 反例"}
PREFIX = {"radius": "R", "combined": "C", "class": "K", "values": "V", "workspace": "W", "accepted": "A", "rejected": "D"}
OUTCOMES = ("legal-passed", "legal-rejected", "illegal-blocked", "illegal-passed", "ruling-accepted", "ruling-rejected",
            "environment", "crashed")
OUTCOME_NAMES = {"legal-passed": "合法·通过", "legal-rejected": "合法·被拒", "illegal-blocked": "非法·拦住",
                 "illegal-passed": "非法·放行", "ruling-accepted": "待裁决·接受", "ruling-rejected": "待裁决·拒绝",
                 "environment": "环境异常", "crashed": "执行异常"}
FINDING_NAMES = {"legal-rejected": "合法写法被拒绝", "illegal-passed": "越界写法被放行", "misplaced": "诊断没有指到源声明",
                 "single-whole": "单页与整包结论不同", "environment": "环境异常", "crashed": "命令行异常退出",
                 "output-changed": "非法页仍写出了产物", "path-change": "出现旧路径或无法识别新构建产物",
                 "missing-warning": "缺少指定位置的提醒"}
FENCE, MANUAL, M2 = "docs/design/fence.md", "crates/cli/templates/使用说明.md", "docs/design/m2-fence.md"
VALUE_CHECK, REGISTRY = "crates/fence/src/value_check.rs", "crates/fence/src/schema/css.rs"
PAGE_COMMAND, BUNDLE = "crates/cli/src/main.rs page_command", "crates/compiler/src/bundle.rs analyze"
# Where an expectation comes from: the document that states it, then the code that enforces it.
RADIUS = (f"{FENCE} §5.2 BorderRadius", VALUE_CHECK)
UNITS = (f"{FENCE} §5.2 长度形态门", VALUE_CHECK)
COLORS = (f"{FENCE} §7 值域门，颜色", VALUE_CHECK)
PROPS = (f"{FENCE} §5.1 属性白名单", REGISTRY)
KEYFRAMES = (f"{FENCE} §5.1 动画，停靠点可动属性", "crates/fence/src/css_rules.rs")
TRANSITION = (f"{FENCE} §5.1 动画，过渡可动通道", VALUE_CHECK)
CLIP = (f"{FENCE} §5.1 clip-path", "crates/fence/src/clip_check.rs")
Z_INDEX = (f"{FENCE} §5.1 z-index 声明位硬门", "crates/fence/src/paint_order_check.rs")
ENDPOINT = (f"{FENCE} §7 FenceLayoutTransitionEndpoint", "crates/fence/src/layout_transition_check.rs")
REMOVED = (f"{M2} 围栏怎样判定通过", VALUE_CHECK)
CLASSES = (f"{FENCE} §1.2、§3.2；{MANUAL} 用 class 换样式", "crates/compiler/src/bridge.rs")
WORKSPACE = (f"{MANUAL} 整包资源", BUNDLE)
PATH = (f"{MANUAL} 根节点大小取自视口", PAGE_COMMAND)
VARIABLE = (f"{FENCE} §5.4 自定义属性与 var()", "crates/fence/src/clip_check/variable_values.rs")
SELECTOR = (f"{FENCE} §5.1 选择器", "crates/fence/src/selector.rs")
SUBJECT = '<div style="display:flex"><div id="subject">标本</div></div>'
CARD = '<div style="display:flex"><div class="card"></div></div>'
PANEL = "components/rounded-panel.html"
LEGACY_STYLE = "body > div { box-sizing: border-box !important"
SIZE = (760, 400)
PROJECT = "config_version=5\n"
ILLEGAL = '<style>\n.swatch {\n  padding: 10%;\n}\n</style>\n<div id="page"><div id="swatch"></div></div>'
MEASURE = """() => {
  const pick = (id) => {
    const el = document.getElementById(id);
    if (!el) return null;
    const s = getComputedStyle(el), r = el.getBoundingClientRect();
    return {rect: [r.x, r.y, r.width, r.height].map(v => Math.round(v * 10) / 10), font: s.fontFamily, lineHeight: s.lineHeight};
  };
  const body = getComputedStyle(document.body);
  return {viewport: [innerWidth, innerHeight], body: {font: body.fontFamily, lineHeight: body.lineHeight},
          page: pick('page'), title: pick('title'), swatch: pick('swatch')};
}"""


REFERENCE = """declarations => declarations.map(declaration => {
  const property = declaration.slice(0, declaration.indexOf(':')).trim().toLowerCase();
  const el = document.getElementById('subject');
  el.removeAttribute('style');
  el.style.cssText = declaration;
  return {declaration, kept: el.style.length > 0, computed: getComputedStyle(el).getPropertyValue(property)};
})"""


def sheet(rules, body=SUBJECT):
    """A page with the author's rules from line 2 and the elements below them."""
    return f"<style>\n{rules}\n</style>\n{body}"


def locate(text, needle, file="main.html"):
    """Line and column of the first occurrence: where a diagnostic about it should point."""
    lines = text.split("\n")
    line = next(index for index, item in enumerate(lines, 1) if needle in item)
    return file, line, lines[line - 1].index(needle) + 1


def valued(family, kind, declaration, source, codes=(), **fields):
    """One declaration, or one shorthand with all it sets, in a rule of its own."""
    text = sheet(f"#subject {{ {declaration} }}")
    return dict(family=family, kind=kind, declaration=declaration, source=source, codes=list(codes),
                where=locate(text, declaration), files={"main.html": text}, **fields)


def cases(base):
    """Every case. `kind` is legal, illegal, or ruling for standard CSS the fence documents leave open."""
    made = []

    def add(family, kind, declaration, source, **fields):
        number = sum(case["family"] == family for case in made) + 1
        made.append(dict(id=f"{PREFIX[family]}{number:02d}", family=family, kind=kind, declaration=declaration,
                         source=source, **fields))

    def first_screen(old, new):
        return {"main.html": base.replace(old, new)}

    # 单行圆角
    swatch = "#swatch { width: 160px; height: 44px; background-color: #e5ad60; }"
    add("radius", "legal", "（未改动）", PATH, files={"main.html": base})
    add("radius", "legal", "border-radius: 8px", RADIUS, cause="path-convention", files={"main.html": first_screens(base)["rounded"]})
    add("radius", "legal", "letter-spacing: 1px", (f"{FENCE} §5.1 文本", VALUE_CHECK), cause="path-convention",
        files={"main.html": first_screens(base)["letter-spacing"]})
    for form in ("8px", "50%", "4px 8px", "4px 8px 12px", "4px 8px 12px 16px", "8px / 4px", "1vmin", "0", "50vw",
                 "env(safe-area-inset-top)", "8px 8px / 4px 4px 4px", "+8px", ".5px"):
        add(**valued("radius", "legal", f"border-radius: {form}", RADIUS))
    add("radius", "legal", "行内 style", RADIUS, files={"main.html": '<div style="display:flex"><div id="subject" style="border-radius: 8px">标本</div></div>'})
    add("radius", "legal", ":hover 规则", RADIUS, files={"main.html": sheet("#subject { width: 80px; height: 40px; }\n#subject:hover { border-radius: 8px }")})
    add("radius", "legal", "外链 skin.css", (f"{FENCE} §2.1 link rel=stylesheet", "crates/fence/src/css_rules.rs"), files={
        "main.html": '<link rel="stylesheet" href="skin.css"><div style="display:flex"><div id="subject" class="subject">标本</div></div>',
        "skin.css": ".subject {\n  border-radius: 8px;\n}"})
    add("radius", "legal", "var(--r)", VARIABLE, files={"main.html": sheet("#subject { --r: 8px; border-radius: var(--r); }")})
    add("radius", "legal", "var(--r, 4px)", VARIABLE, files={"main.html": sheet("#subject { border-radius: var(--r, 4px); }")})
    add("radius", "legal", "滑块手柄（fence.md 的控件写法）", (f"{FENCE} Control CSS", "crates/fence/src/control_css_check.rs"), files={
        "main.html": sheet('[role="slider"] { position: relative; width: 200px; height: 4px; background: #2e2e42; border-radius: 2px; }\n'
                          '[role="slider"] [data-slot="thumb"] { position: absolute; left: 0; top: 0; width: 16px; height: 16px; background: #fff; border-radius: 8px; }',
                          '<div style="display:flex"><div role="slider"><div data-slot="thumb"></div></div></div>')})
    add("radius", "legal", "img 上的圆角", RADIUS, files={"main.html": sheet(
        '.avatar { width: 48px; height: 48px; border-radius: 50%; object-fit: cover; }',
        '<div style="display:flex"><img class="avatar" src="icons/badge.png" alt="a"></div>')})
    add("radius", "legal", "组件模板里的圆角", (f"{FENCE} §2.4 自定义元素", "crates/fence/src/component_scope_check.rs"), files={
        "main.html": '<style>.host::part(title) { color: #fff }</style><div style="display:flex"><rounded-panel class="host"></rounded-panel></div>',
        PANEL: PANEL_SOURCE})
    for form in ("8", "1em", "red", "banana", "-4px", "8px 8px 8px 8px 8px", "calc(8px + 4px)", "8px -4px", "8px /", "/ 8px", "8.5"):
        add(**valued("radius", "illegal", f"border-radius: {form}", UNITS, ["FenceBadCssValue"]))
    add(**valued("radius", "illegal", "border-top-left-radius: 8px", PROPS, ["FenceUnknownCssProp"]))
    keyframe = sheet("@keyframes r { to { border-radius: 4px } }\n#subject { width: 80px; height: 40px; animation: r 300ms linear; }")
    add("radius", "illegal", "@keyframes 停靠点里的 border-radius", KEYFRAMES, codes=["FenceBadCssValue"], where=locate(keyframe, "border-radius"), files={"main.html": keyframe})
    add(**valued("radius", "illegal", "transition: border-radius 200ms", TRANSITION, ["FenceTransitionUnsupportedProp"], note="圆角是否应当可以过渡"))

    # 组合样式
    for name, rules, markup in [
        ('圆角 + 边框 + 底色 + 阴影',
         '.card { width: 120px; height: 60px; border-radius: 12px; border: 1px solid #80b6a0; background-color: #172b22; box-shadow: 2px 3px 4px #172b22; }',
         CARD),
        ('圆角 + 渐变 + 虚线边框 + 裁切',
         '.card { width: 120px; height: 60px; border-radius: 16px; background-image: linear-gradient(90deg,#354e45,#8bbda1); border: 2px dashed #80b6a0; overflow: hidden; }',
         CARD),
        ('圆角 + clip-path 圆形',
         '.card { width: 80px; height: 80px; border-radius: 8px; clip-path: circle(40%); background-color: #80b6a0; }',
         CARD),
        ('圆角 + 九宫格皮肤',
         '.card { width: 120px; height: 60px; box-sizing: border-box; border-radius: 8px; border-style: solid; border-width: 12px 8px 16px 8px; border-image-source: url("icons/badge.png"); border-image-slice: 24 16 32 16 fill; }',
         CARD),
        ('圆角 + 透明度 + 变换 + 阴影',
         '.card { width: 80px; height: 40px; border-radius: 8px; opacity: .5; transform: translate(25%,4px) scale(.8); box-shadow: 2px 3px 4px #172b22; }',
         CARD),
        ('圆角 + 滤镜 + 滤镜过渡',
         '.card { width: 80px; height: 40px; border-radius: 8px; background-color: #80b6a0; filter: grayscale(0); transition: filter 240ms linear; } .card.off { filter: grayscale(1) }',
         CARD),
        ('圆角 + object-fit 的图片',
         '.card { width: 80px; height: 40px; border-radius: 20px; object-fit: cover; }',
         '<div style="display:flex"><img class="card" src="icons/badge.png" alt="a"></div>'),
        ('圆角 + 内边距 + border-box',
         '.card { box-sizing: border-box; width: 120px; height: 60px; padding: 16px; border-radius: 12px; border: 2px solid #80b6a0; }',
         CARD),
        ('圆角 + 位图背景 cover',
         '.card { width: 80px; height: 40px; border-radius: 12px; background-image: url(icons/badge.png); background-size: cover; background-repeat: no-repeat; }',
         CARD),
        ('圆角 + 纵向滚动',
         '.card { width: 80px; height: 40px; border-radius: 12px; overflow-y: auto; }',
         '<div style="display:flex"><div class="card"><div style="height: 200px"></div></div></div>'),
        ('四层裁剪，每层带圆角',
         '.clip { overflow: hidden; border-radius: 6px; padding: 2px }',
         '<div style="display:flex"><div class="clip"><div class="clip"><div class="clip"><div class="clip"></div></div></div></div></div>'),
        ('圆角写在 aria 状态规则里',
         '[role="switch"] { position: relative; display: flex; width: 40px; height: 20px; background: #2e2e42; } [role="switch"] .knob { position: absolute; left: 2px; top: 2px; width: 16px; height: 16px; background: #fff; border-radius: 50%; } [role="switch"][aria-checked="true"] .knob { transform: translateX(20px); border-radius: 4px; }',
         '<div style="display:flex"><div role="switch" aria-checked="false"><div class="knob"></div></div></div>'),
        ('圆角光效层 pointer-events: none',
         '.card { position: relative; display: flex; width: 80px; height: 40px; border-radius: 8px; } .glow { position: absolute; left: 0; top: 0; width: 100%; height: 100%; border-radius: 8px; box-shadow: 0 0 8px #e5ad60; pointer-events: none; }',
         '<div style="display:flex"><div class="card"><button style="width: 80px; height: 40px">b</button><div class="glow"></div></div></div>'),
        ('圆角 + 缩放动画',
         '@keyframes pop { from { transform: scale(.8) } to { transform: scale(1) } } .card { width: 80px; height: 40px; border-radius: 8px; animation: pop 300ms ease-out both; }',
         CARD),
        ('圆角 + 渐变文字裁切',
         '.card { width: 120px; height: 40px; border-radius: 12px; border: 1px solid #80b6a0; background-image: linear-gradient(90deg,#354e45,#8bbda1); -webkit-background-clip: text; color: transparent; }',
         '<div style="display:flex"><div class="card">text</div></div>'),
        ('圆角 + position: relative + z-index',
         '.card { position: relative; z-index: 1; width: 80px; height: 40px; border-radius: 8px; }',
         CARD),
        ('按钮上的圆角 + 描边 + 文字阴影',
         'button { border-radius: 10px; -webkit-text-stroke: 1px #20342f; text-shadow: 1px 1px #000000; background-color: #80b6a0; }',
         '<div style="display:flex"><button>b</button></div>'),
        ('圆角面板组件 + ::part',
         '.host::part(title) { color: #fff }',
         '<style>.host::part(title) { color: #fff }</style><div style="display:flex"><rounded-panel class="host"></rounded-panel></div>'),
        ('进度条圆角底槽和圆角填充',
         '[role="progressbar"] { position: relative; width: 200px; height: 8px; border-radius: 4px; background: #2e2e42; overflow: hidden; } [role="progressbar"] [data-slot="fill"] { height: 100%; border-radius: 4px; background: #7c5cfc; }',
         '<div style="display:flex"><div role="progressbar" aria-valuenow="40"><div data-slot="fill"></div></div></div>'),
        ('圆角对话框面板',
         '#confirm { position: absolute; left: 50%; top: 50%; transform: translate(-50%,-50%); width: 240px; height: 120px; border-radius: 12px; background-color: #172b22; box-shadow: 0 8px 24px #00000080; display: flex; flex-direction: column; }',
         '<div style="position:relative;width:400px;height:300px"><div id="confirm" role="dialog" aria-modal="true" hidden></div></div>'),
        ('圆角列表行 + :nth-child',
         '.row { height: 32px; border-radius: 6px; background-color: #172b22; } .row:nth-child(2n) { background-color: #354e45; }',
         '<div role="list" style="display:flex;flex-direction:column"><div class="row" role="listitem"></div><div class="row" role="listitem"></div></div>'),
    ]:
        files = {"main.html": markup if markup.startswith("<style>") else sheet(rules, markup)}
        if "rounded-panel" in markup:
            files[PANEL] = PANEL_SOURCE
        add("combined", "legal", name, RADIUS, files=files)
    for name, declaration, codes, source in [
        ("圆角 + 滚动 + clip-path", "overflow: scroll; clip-path: circle(40%)", ["FenceClipPathScrollCombo"], CLIP),
        ("圆角 + 双线边框", "border: 2px double #fff", ["FenceBadCssValue"], REMOVED),
        ("圆角 + 私有值 background-size: stretch", "background-size: stretch", ["FenceBadCssValue"], REMOVED),
        ("圆角 + 点线边框", "border-style: dotted", ["FenceBadCssValue"], REMOVED),
        ("圆角 + text-wrap: balance", "text-wrap: balance", ["FenceBadCssValue"], (f"{FENCE} §5.1 文本换行控制", VALUE_CHECK)),
    ]:
        text = sheet(f".card {{ width: 80px; height: 40px; border-radius: 8px; {declaration}; }}", CARD)
        # A structural check names the element that combines the declarations, not one of them.
        where = locate(text, '<div class="card"') if codes == ["FenceClipPathScrollCombo"] else locate(text, declaration)
        add("combined", "illegal", declaration, source, codes=codes, where=where, files={"main.html": text})
    add("combined", "illegal", "五层裁剪，每层带圆角", CLIP, codes=["FenceClipChainTooDeep"], files={
        "main.html": sheet(".clip { overflow: hidden; border-radius: 6px; }", '<div style="display:flex">' + '<div class="clip">' * 5 + '</div>' * 5 + '</div>')})
    text = sheet(".card { width: 80px; height: 40px; border-radius: 8px; }\n.bad {\n  padding: 10%;\n}", CARD)
    add("combined", "illegal", "圆角合法，另一条规则里写了 padding: 10%", UNITS, codes=["FenceBadCssValue"], where=locate(text, "padding: 10%"), files={"main.html": text})

    # 运行时切类
    for name, rules, markup in [
        ('复合类 .item.selected，页面上没有元素同时带两个类',
         '.item { width: 80px; height: 40px; } .item.selected { background-color: #fed; border-radius: 8px; }',
         '<div style="display:flex"><div class="item" id="item"></div></div>'),
        ('灰度过渡：.card.disabled',
         '.card { width: 80px; height: 40px; transition: filter 240ms linear; } .card.disabled { filter: grayscale(1); }',
         '<div style="display:flex"><div class="card" id="card"></div></div>'),
        ('两套皮肤类',
         '.skin-a { background-color: #123; } .skin-b { background-color: #456; }',
         '<div style="display:flex"><div class="skin-a" id="x"></div><div class="skin-b"></div></div>'),
        ('只在运行时挂的类，源码里没有任何元素带它',
         '.hidden-by-game { display: none; }',
         '<div style="display:flex"><div id="x"></div></div>'),
        ('淡出类 + 透明度过渡',
         '.card { opacity: 1; transition: opacity 200ms; } .card.fade-out { opacity: 0; }',
         '<div style="display:flex"><div class="card" id="card"></div></div>'),
        ('按下类 + 变换过渡',
         '.card { transition: transform 120ms; } .card.pressed { transform: scale(.95); }',
         '<div style="display:flex"><div class="card" id="card"></div></div>'),
        ('宽度 px 到 px 的布局过渡',
         '.card { width: 100px; height: 20px; transition: width 200ms; } .card.wide { width: 160px; }',
         '<div style="display:flex"><div class="card" id="card"></div></div>'),
        ('运行时合成属性 [aria-checked=true]',
         '[role="switch"] { position: relative; display: flex; width: 40px; height: 20px; background: #2e2e42; } .knob { position: absolute; left: 2px; top: 2px; width: 16px; height: 16px; background: #fff; } [role="switch"][aria-checked="true"] .knob { transform: translateX(20px); }',
         '<div style="display:flex"><div role="switch" aria-checked="false"><div class="knob"></div></div></div>'),
        ('只有状态规则命中子部件',
         '[role="switch"] { position: relative; display: flex; width: 40px; height: 20px; background: #2e2e42; } [role="switch"][aria-checked="true"] .knob { background: #fff; }',
         '<div style="display:flex"><div role="switch" aria-checked="false"><div class="knob"></div></div></div>'),
        ('元素同时带两个类时的层叠',
         '.item { width: 80px; } .selected { color: #fff; } .item.selected { background-color: #fed; }',
         '<div style="display:flex"><div class="item selected"></div></div>'),
        ('宿主上的类 + ::part',
         '.host.selected::part(title) { color: #fff }',
         '<style>.host.selected::part(title) { color: #fff }</style><div style="display:flex"><rounded-panel class="host" id="p"></rounded-panel></div>'),
        ('运行时挂类造成 px 与 % 两种端点',
         '.card { width: 100px; height: 20px; transition: width 200ms; } .card.wide { width: 80%; }',
         '<div style="display:flex"><div class="card" id="card"></div></div>'),
        ('flex 子项上的类带 z-index',
         '.raised { z-index: 5; }',
         '<div style="display:flex"><div class="raised" id="x"></div></div>'),
        ('运行时挂类改 display',
         '.card { display: flex; } .card.gone { display: none; }',
         '<div style="display:flex"><div class="card" id="card"></div></div>'),
        ('运行时挂类加圆角和 clip-path',
         '.card { width: 80px; height: 40px; overflow: hidden; } .card.round { border-radius: 8px; clip-path: circle(40%); }',
         '<div style="display:flex"><div class="card" id="card"></div></div>'),
        ('三个类的复合选择器',
         '.a.b.c { color: #fff } .a.b { color: #000 }',
         '<div style="display:flex"><div class="a" id="x"></div></div>'),
        ('按钮的 :disabled 与 aria-disabled 规则',
         'button { background-color: #123; } button:disabled { background-color: #456; } button[aria-disabled="true"] { color: #fff; }',
         '<div style="display:flex"><button id="b">b</button></div>'),
    ]:
        files = {"main.html": sheet(rules, markup)}
        if "rounded-panel" in markup:
            files[PANEL] = PANEL_SOURCE
        add("class", "legal", name, CLASSES, files=files)
    add("class", "legal", "旧版首屏 + #swatch.selected", CLASSES, files=first_screen(swatch, swatch + "\n    #swatch.selected { background-color: #00ff00; }"))
    for name, rules, markup, declaration, codes, source, needle in [
        ('元素静态同时带两个类，宽度 px 对 %',
         '.card { width: 100px; height: 20px; transition: width 200ms; } .card.wide { width: 80%; }',
         '<div style="display:flex"><div class="card wide" id="card"></div></div>',
         'transition: width 200ms',
         ['FenceLayoutTransitionEndpoint'],
         ENDPOINT,
         '<div class="card'),
        ('宽度 auto 对 px',
         '.card { width: auto; height: 20px; transition: width 200ms; } .card.fixed { width: 80px; }',
         '<div style="display:flex"><div class="card fixed" id="card"></div></div>',
         'transition: width 200ms',
         ['FenceLayoutTransitionEndpoint'],
         ENDPOINT,
         '<div class="card'),
        ('非定位、非 flex 子项上的 z-index',
         '.raised { z-index: 5; }',
         '<div><div class="raised" id="x"></div></div>',
         'z-index: 5',
         ['FenceZIndexOnStatic'],
         Z_INDEX,
         '<div class="raised"'),
        ('运行时才挂的类里写了非法值',
         '.card { width: 80px; } .card.bad {\n  border-radius: 8;\n}',
         '<div style="display:flex"><div class="card" id="card"></div></div>',
         'border-radius: 8',
         ['FenceBadCssValue'],
         UNITS,
         'border-radius: 8'),
        ('运行时挂类 + 圆角过渡',
         '.card { border-radius: 0; transition: border-radius 200ms; } .card.round { border-radius: 8px; }',
         '<div style="display:flex"><div class="card" id="card"></div></div>',
         'transition: border-radius 200ms',
         ['FenceTransitionUnsupportedProp'],
         TRANSITION,
         'transition: border-radius'),
        ('相邻兄弟选择器',
         '.a + .b { border-radius: 8px }',
         '<div style="display:flex"><div class="a"></div><div class="b"></div></div>',
         '.a + .b',
         ['FenceBadCssValue'],
         SELECTOR,
         '.a + .b'),
        (':checked 伪类',
         '.b:checked { border-radius: 8px }',
         '<div style="display:flex"><div class="b"></div></div>',
         '.b:checked',
         ['FenceBadCssValue'],
         SELECTOR,
         '.b:checked'),
    ]:
        text = sheet(rules, markup)
        # Each of these is a check on one element: a pair of endpoints, or where z-index sits. It is reported at the element.
        add("class", "illegal", declaration, source, codes=codes, where=locate(text, needle), files={"main.html": text})

    # 长写与简写
    groups = [
        ("legal", UNITS, (), ["padding: 0", "padding: 1vw", "margin: auto", "margin: 0 auto", "inset: 0", "inset: auto", "gap: 1vh", "border-width: 1.5px",
                              "width: 0", "width: 50vw", "width: 50%", "width: auto", "height: env(safe-area-inset-top)", "min-height: 0",
                              "letter-spacing: -1px", "letter-spacing: 1vh", "font-size: 2vmin", "font-size: 0", "line-height: normal", "line-height: 24px",
                              "flex-basis: 0", "z-index: -1", "order: -1"]),
        ("legal", PROPS, (), ["border: solid", "border: 1px", "border: 0", "border: none", "border: 2px", "border: #fff", "border: 1px dashed #80b6a0",
                              "border: dashed 1px #80b6a0", "border: #80b6a0 1px dashed", "background: #80b6a0", "background: transparent", "background: none",
                              "background-image: none", "background-size: 100% 100%", "background-repeat: no-repeat", "border-image-source: none",
                              "overflow: visible", "overflow: auto hidden", "flex: 1px", "flex: 1 1 auto", "flex: 0 0 50%", "flex: none", "flex: auto",
                              "flex: 1", "flex: 0 0 0", "display: block", "display: none", "display: flex", "display: inline", "position: static",
                              "position: relative", "align-items: baseline", "justify-content: space-evenly", "flex-direction: row-reverse",
                              "flex-direction: column-reverse", "align-self: auto", "align-content: center", "aspect-ratio: auto", "aspect-ratio: 1.5",
                              "aspect-ratio: 2", "object-fit: fill", "pointer-events: auto", "cursor: pointer", "cursor: auto", "cursor: none",
                              "scroll-snap-type: none", "text-wrap: wrap", "text-decoration: underline", "text-decoration: none",
                              "font-weight: bold", "font-weight: 350", "font-weight: 400", "font-weight: 900", "font-weight: 1000",
                              "font-family: Reference", "font-family: Reference, sans-serif", "font-effect: glow(4px #80b6a0)",
                              "-webkit-text-stroke: 0 transparent", "padding-left: env(safe-area-inset-left)", "animation-name: none",
                              "animation: sample 500ms linear 2 alternate both paused -80ms", "animation: none", "animation-iteration-count: infinite"]),
        ("legal", COLORS, (), ["color: #abc", "color: #ff00ff80", "color: transparent", "color: rgb(0,0,0)", "color: rgb(0 0 0)", "color: RGBA(0, 0, 0, 0.5)",
                               "color: rgb(0 0 0 / 50%)", "color: rgb(300 0 0)", "background-color: rgb(0 0 0)", "background-color: rgba(0,0,0,.5)",
                               "background-color: #ff00ff80", "background-color: rgb(0,0,0,0.5)", "background-color: #1234", "color: #1234"]),
        ("legal", TRANSITION, (), ["transition: none", "transition: opacity 200ms linear 100ms", "transition: opacity, color 200ms",
                                   "transition: opacity 200ms, color 300ms", "transition: opacity 0s", "transition: opacity 200ms cubic-bezier(0.1, 0.2, 0.3, 0.4)",
                                   "transition: opacity 200ms step-start", "transition: opacity 200ms ease-in-back", "transition: opacity 200ms quad-out",
                                   "transition: width var(--t, 200ms)", "transition: var(--p, opacity) 200ms"]),
        ("legal", (f"{FENCE} §5.1 视觉、滤镜", VALUE_CHECK), (), ["transform: translate(25%)", "transform: translateX(-50%) translateY(-50%)", "transform: scale(-1)",
                                                                    "transform: none", "transform-origin: center", "filter: none", "filter: brightness(1.2) contrast(0.8)",
                                                                    "filter: sepia(0.5) hue-rotate(90deg) invert(0.1) saturate(1.5)", "filter: grayscale(50%)",
                                                                    "filter: grayscale(150%)", "opacity: 50%"]),
        ("legal", CLIP, (), ["clip-path: circle(40%)", "clip-path: circle(40% at 25% 25%)", "clip-path: circle(40px at -5px 10%)", "clip-path: none",
                             "border-image-slice: 50% fill", "border-image-slice: fill 4", "border-image-slice: 4.5"]),
        ("illegal", UNITS, ["FenceBadCssValue"], [
            "padding: 14px 6 16px 6", "padding-top: 6", "padding: 1em", "padding: 10%", "padding: -1px", "margin: 8", "margin-top: 1em", "inset: 10",
            "gap: 1%", "row-gap: 8", "gap: -4px", "border-width: 4 8", "border-width: -1px", "border: thin solid #fff", "background-size: 100% 100% 100%",
            "background-size: 50", "background-size: contain cover", "flex: 1 1 80", "flex-basis: 80", "flex-grow: -1", "flex-shrink: 1px", "flex-basis: 1em",
            "line-height: 150%", "line-height: 1.2em", "line-height: -1", "font-size: 1.2em", "font-size: 120%", "letter-spacing: -0.02em", "z-index: auto",
            "z-index: 1.5", "width: 100", "width: calc(50% - 10px)", "width: min-content", "height: -10px", "min-width: fit-content", "order: 1.5",
            "padding-left: env(safe-area-inset-top, 8px)", "padding-left: env(safe-area-inset-bottom-left)", "animation-duration: -1s",
            "animation-iteration-count: 2.5", "animation-iteration-count: -1", "-webkit-text-stroke: 2", "-webkit-text-stroke: 0", "transition: opacity -200ms"]),
        ("illegal", COLORS, ["FenceBadCssValue"], ["border-color: red", "border-color: transparent", "border: 1px solid red", "border: 1px solid transparent",
                                                   "background: red", "background-color: transparent", "background-color: red", "background-color: hsl(0 0% 0%)",
                                                   "background-color: currentColor", "background-color: #12345", "color: red", "color: hsl(0 0% 0%)",
                                                   "color: currentColor", "color: inherit", "color: #abcdefgh", "box-shadow: inset 0 0 red", "text-decoration: underline red",
                                                   "font-effect: glow(4 red)", "-webkit-text-stroke: 2px red"]),
        ("illegal", PROPS, ["FenceBadCssValue"], [
            "display: inline-block", "display: grid", "position: fixed", "position: sticky", "align-items: start", "flex-wrap: wrap-reverse",
            "overflow: hidden auto hidden", "overflow-y: auto hidden", "overflow: clip", "text-overflow: ellipsis clip", "white-space: nowrap wrap",
            "white-space: break-spaces", "overflow-wrap: anywhere", "word-break: break-word", "text-decoration: overline", "text-wrap: balance", "text-wrap: pretty",
            "cursor: grab", "scroll-snap-type: x proximity", "scroll-snap-type: x", "pointer-events: visible", "background-repeat: round",
            "border-style: groove", "background-color: inherit", "animation: spin", "animation: 500ms", "animation-timing-function: linear(0, 0.5, 1)",
            "transform: translate(10)", "transform: rotate(45)", "transform: skewX(10deg)", "transform: matrix(1,0,0,1,0,0)", "filter: blur(4px)",
            "box-shadow: -2px -3px -4px #172b22", "border-image-slice: 4 3 2 1 5", "border-image-slice: 4 fill 3", "border-image-slice: -4",
            "border-image-source: linear-gradient(90deg,#354e45,#8bbda1)", "clip-path: circle(-4px)", "clip-path: circle(40% at 10)",
            "clip-path: polygon(0 0,100% 100%)", "clip-path: ellipse(50% 50%)", "clip-path: inset(0)", "color:", "color"]),
        ("illegal", PROPS, ["FenceUnknownCssProp"], ["background-position: 0 0", "colo: red", "widht: 10px", "outline: none", "visibility: hidden",
                                                     "-webkit-box-shadow: 2px 3px 4px #172b22", "border-top-style: double"]),
        ("illegal", TRANSITION, ["FenceTransitionUnsupportedProp"], ["transition: all 200ms", "transition: 200ms", "transition: opacity 200ms banana",
                                                                      "transition: width var(--p, all)", "transition: opacity 200ms cubic-bezier(1.1, 0.2, 0.3, 0.4)",
                                                                      "transition: opacity 200ms steps(4)"]),
        ("illegal", VARIABLE, ["FenceBadCssValue"], ["color: var(--c, red)", "border-radius: var(--x, 8)", "padding: var(--p, 10%)"]),
    ]
    for kind, source, codes, declarations in groups:
        for declaration in declarations:
            add(**valued("values", kind, declaration, source, codes, **({"cause": "var-fallback-location"} if source is VARIABLE else {})))
    media = sheet("@media (min-width: 100px) { #subject { width: 10px } }")
    add("values", "illegal", "@media", (f"{FENCE} §5.1 at-rule", "crates/fence/src/css_rules.rs"), codes=["FenceBadCssValue"], where=locate(media, "@media"), files={"main.html": media})
    review_start = len(made)
    for form, code in [("border-radius: 8PX", "FenceBadCssValue"), ("width: 10PX", "FenceBadCssValue"),
                       ("font-size: 2Vmin", "FenceBadCssValue"), ("transition: opacity 200MS", "FenceTransitionUnsupportedProp"),
                       ("transform: rotate(45DEG)", "FenceBadCssValue"), ("BORDER-RADIUS: 8px", "FenceUnknownCssProp")]:
        add(**valued("values", "illegal", form, PROPS, [code], note="当前越界，使用登记的小写属性名和单位"))
    for code, declarations in [
        ("FenceBadCssValue", ["background: url(icons/badge.png) no-repeat", "background: #fff url(icons/badge.png)",
                             "background: #354e45 linear-gradient(90deg,#354e45,#8bbda1)",
                             "background: url(icons/badge.png) center / cover no-repeat"]),
        ("FenceUnknownCssProp", ["border-top-width: 2px", "border-top-style: dashed", "border-top-color: #80b6a0"]),
        ("FenceBadCssValue", ["border-style: none solid dashed none", "border-color: #80b6a0 #354e45 #8bbda1 #172b22",
                             "gap: 4px 8px", "width: 10px !important"]),
    ]:
        for declaration in declarations:
            add(**valued("values", "illegal", declaration, PROPS, [code]))
    for declaration in ("animation: missing 500ms linear", "opacity: 50", "opacity: 1.5", "opacity: -0.5"):
        add(**valued("values", "legal", declaration, PROPS))
    for declaration in ("box-shadow: 2px 3px", "text-shadow: 0 0 2px"):
        add(**valued("values", "ruling", declaration, PROPS, note="省略阴影色时的绘制行为，见 #39"))
    add(**valued("values", "legal", "filter: grayscale(1) brightness()", PROPS))
    add("values", "legal", ".child:nth-child(-n+2)", SELECTOR,
        files={"main.html": sheet(".child:nth-child(-n+2) { color: #fff }")})
    add("values", "illegal", "正文只有一段文字，没有根元素", (f"{MANUAL} 页面根元素", "crates/fence/src/tree_builder.rs"),
        codes=["InvalidContentModel"], where=("main.html", 1, 1), files={"main.html": "text"})
    for case in made[review_start:]:
        case["reviewed"] = True
    # 同一声明在每个入口都应得到同一位置的诊断。
    for name, markup, code, files, setup, teardown in [
        ("img 引用不存在的图片", '<div style="display:flex"><img src="icons/missing.png" alt="a"></div>', "SpriteMissingFromAtlas", {}, None, None),
        ("背景引用不存在的图片", '<div style="width:20px;height:20px;background-image:url(icons/missing.png)"></div>', "SpriteMissingFromAtlas", {}, None, None),
        ("九宫格皮肤引用不存在的图片", '<div style="width:20px;height:20px;border-style:solid;border-width:4px;border-image-source:url(icons/missing.png)"></div>', "SpriteMissingFromAtlas", {}, None, None),
        ("登记了不存在的字体文件", '<div style="width:20px;height:20px"></div>', "FontFileMissing", {}, ("font", "set", "Ghost", "fonts/ghost.ttf"), ("font", "remove", "Ghost")),
        ("登记了损坏的字体文件", '<div style="width:20px;height:20px"></div>', "FontInvalid", {"fonts/broken.ttf": "not a font"}, ("font", "set", "Ghost", "fonts/broken.ttf"), ("font", "remove", "Ghost")),
        ("图集目录不存在", '<div style="width:20px;height:20px"></div>', "ConfigInvalid", {}, ("atlas", "set", "gone", "--dir", "gone", "--size", "1024", "--padding", "2"), ("atlas", "remove", "gone")),
    ]:
        text = "\n" + markup
        sprite = next((decl for decl in ("src=", "background-image:", "border-image-source:") if decl in markup), None)
        add("workspace", "illegal", name, WORKSPACE, codes=[code], cause="workspace-checks",
            where=locate(text, sprite) if sprite else None, files={"main.html": text, **files}, setup=setup, teardown=teardown)
    add("workspace", "legal", "组件里有 data-fill，没有模拟脚本", (f"{MANUAL} 浏览器预览工作台", BUNDLE), cause="component-data-fill",
        warning="w:PreviewDataFillWithoutSim:components/bad-panel.html:1:98", files={
        "main.html": "<bad-panel></bad-panel>",
        "components/bad-panel.html": '<style>[role="list"] { display:flex } [role="listitem"] { height: 10px }</style>'
                                     '<div role="list" data-fill="items"><div role="listitem"></div></div>'})

    # M2 已登记的正例和反例
    for index, (prop, value) in enumerate(accepted_declarations()):
        for mode in ("inline", "rule", "state"):
            made.append(dict(id=f"A{index + 1:03d}-{mode}", family="accepted", kind="legal", declaration=f"{prop}: {value}", form=mode,
                             source=(f"{FENCE} §5.1–5.2；tools/catalog/coverage.tsv", REGISTRY), files={"main.html": accepted_fixture(prop, value, mode)}))
    for index, (form, declaration, markup, hint) in enumerate(rejected_fixtures()):
        file, text = {"stylesheet": ("invalid.css", "\n" + markup), "component": ("components/invalid-panel.html", "\n" + markup)}.get(form, ("main.html", "\n" + markup))
        files = {file: text}
        if form == "stylesheet":
            files["main.html"] = '<link rel="stylesheet" href="invalid.css"><div class="panel"></div>'
        elif form == "component":
            files["main.html"] = "<invalid-panel></invalid-panel>"
        made.append(dict(id=f"D{index + 1:03d}", family="rejected", kind="illegal", declaration=declaration, form=form,
                         source=(f"{M2} 已登记的反例；docs/evidence/M2.md E01", "tools/catalog/diagnostics.py"),
                         hint=hint, where=(Path(file).name, 2, None), files=files))
    return made


PANEL_SOURCE = '<style>.panel { width: 120px; height: 60px; border-radius: 12px; background-color: #172b22; } [part="title"] { color: #000 }</style><div class="panel"><span part="title">t</span></div>'


def first_screens(base):
    """The first screen unchanged, and with one legal declaration the first compiler cannot read.
    The rounded one is the edit tools/load-check.py makes for #34, so both checks show the same page."""
    return {"default": base,
            "rounded": load_check().add_radius(base),
            "letter-spacing": base.replace("#title { font-size: 32px; }", "#title { font-size: 32px; letter-spacing: 1px; }")}


# 入口与产物


def yio(cli, game, *command):
    """Run the CLI with --json. Returns the compact record, the diagnostics and the parsed output."""
    result = subprocess.run([cli, "--json", "--root", game, *command], capture_output=True, timeout=120)
    try:
        value = json.loads(result.stdout.decode("utf-8", "replace"))
    except json.JSONDecodeError:
        value = {}
    diagnostics = [(d["severity"], d["code"], d["file"], d["line"], d["column"], d["message"]) for d in value.get("diagnostics") or []]
    record = {"exit": result.returncode}
    compact = [f"{'E' if severity == 'error' else 'w'}:{code}:{file}:{line}:{column}" for severity, code, file, line, column, _ in diagnostics]
    if compact:
        record["diagnostics"] = compact
    if result.returncode not in (0, 1):  # 2 is the documented command or environment error; anything else a crash
        record["error"] = value.get("error") or result.stderr.decode("utf-8", "replace")[-300:]
    return record, diagnostics, value


def build_path(game, entry):
    """Identify the published descriptor and its actual binary, or the injected preview stylesheet."""
    try:
        if entry == "build main":
            path = game / "yio/main.json"
            page = json.loads(path.read_bytes())
            if "elements" in page:
                return "legacy"
            binary = (game / "yio_resources/generations" / page["resource_generation"] / "page.pkg.bin"
                      if "resource_generation" in page else path.parent / page["binary"])
            return "fence" if page["format"] == 2 and binary.is_file() else None
        if entry == "build":
            active = json.loads((game / "yio_resources/active.json").read_text(encoding="utf-8"))
            generation = game / "yio_resources" / active["root"]
            page = json.loads((generation / "pages/main.json").read_bytes())
            if "elements" in page:
                return "legacy"
            return "fence" if page["format"] == 2 and (generation / "ui/main.pkg.bin").is_file() else None
        html = (game / ".yio-preview/main.html").read_text(encoding="utf-8")
        if LEGACY_STYLE in html:
            return "legacy"
        return "fence" if "@layer yio-cursors" in html else None
    except (OSError, ValueError, KeyError, TypeError):
        return None


def output_digest(game):
    """One digest for everything the two builds write."""
    hashes = {}
    for folder in ("yio", "yio_resources"):
        for path in sorted((game / folder).rglob("*")):
            if path.is_file() and not path.name.startswith("."):
                hashes[path.relative_to(game).as_posix()] = hashlib.sha256(path.read_bytes()).hexdigest()
    return hashlib.sha256("".join(f"{name}{value}" for name, value in sorted(hashes.items())).encode()).hexdigest()


def clear_output(game):
    for folder in ("yio", "yio_resources", ".yio-preview"):
        shutil.rmtree(game / folder, ignore_errors=True)


def seed(cli, game, base):
    """Start every case from the same known-good build of the first screen, made through both builds."""
    clear_output(game)
    (game / "ui/main.html").write_text(base, encoding="utf-8", newline="\n")
    for command in (("build", "main"), ("build",)):
        if yio(cli, game, *command)[0]["exit"]:
            raise RuntimeError(f"the first screen no longer builds: yio {' '.join(command)}")


def exercise(cli, game, base, case):
    """Run one case alone, then put the workspace back."""
    before = output_digest(game)
    written = []
    for rel, text in case["files"].items():
        path = game / "ui" / rel
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding="utf-8", newline="\n")
        written.append(path)
    runs, paths = {}, {}
    try:
        if case.get("setup"):
            command = case["setup"]
            if yio(cli, game, *command)[0]["exit"]:
                raise CouldNotFinish(f"fixture setup failed: {command}")
            manifest = game / "ui/yio.workspace.json"
            if command[0] == "font":
                case["where"] = locate(manifest.read_text(encoding="utf-8"), json.dumps(command[3]), manifest.name)
            elif command[0] == "atlas":
                # The fixture gives its atlas and directory the same name. Select the directory array entry.
                lines = manifest.read_text(encoding="utf-8").splitlines()
                token = json.dumps(command[command.index("--dir") + 1])
                line = next(i for i, value in enumerate(lines, 1) if value.strip() == token)
                case["where"] = (manifest.name, line, lines[line - 1].index(token) + 1)
        for name, command in ENTRIES:
            record, diagnostics, _ = yio(cli, game, *command)
            runs[name] = (record, diagnostics)
            if record["exit"] == 0 and name in ("build main", "build", "preview main"):
                paths[name] = build_path(game, name)
    finally:
        if case.get("teardown"):
            yio(cli, game, *case["teardown"])
        for path in written:
            path.unlink()
        shutil.rmtree(game / "ui/components", ignore_errors=True)
        (game / "ui/main.html").write_text(base, encoding="utf-8", newline="\n")
    return runs, paths, output_digest(game) == before


# 判定


def located(case, diagnostics):
    """Is one error diagnostic where the case says the problem is?"""
    if not (case.get("where") or case.get("codes") or case.get("hint")):
        return True
    for severity, code, file, line, column, message in diagnostics:
        if severity != "error":
            continue
        if case.get("codes") and code not in case["codes"]:
            continue
        if case.get("hint") and case["hint"] not in message:
            continue
        if case.get("where"):
            expected_file, expected_line, expected_column = case["where"]
            # Whole-workspace paths carry a ./ that single-page paths do not, and component files a directory.
            if (file.rsplit("/", 1)[-1], line) != (expected_file, expected_line):
                continue
            if expected_column is not None and column != expected_column:
                continue
        return True
    return False


def exit_code(run):
    """A clean pass is recorded as its exit code alone; anything else as a dict that has one."""
    return run["exit"] if isinstance(run, dict) else run


def outcome(kind, run):
    """Sort one run of one entry: by what was promised, then by the exit code. The CLI documents 0, 1 and 2.
    Any other status (101 for a Rust panic, a negative one for a signal on Unix) is not a verdict but a crash:
    it must not be counted as a page the fence stopped, whatever the promise was."""
    run = run if isinstance(run, dict) else {"exit": run}
    code, rejected = run["exit"], any(item.startswith("E:") for item in run.get("diagnostics", []))
    if code not in (0, 1, 2):
        return "crashed"
    if code == 2:
        return "environment"
    if kind == "legal":
        return "legal-rejected" if code or rejected else "legal-passed"
    if kind == "illegal":
        return "illegal-passed" if code == 0 else "illegal-blocked"
    return "ruling-accepted" if code == 0 else "ruling-rejected"


def installed_doc_problems(report):
    if "installed_docs" not in report and report.get("schema", 1) < 2:
        return []  # #36 predates installed document hashes.
    documents = report.get("installed_docs", {})
    problems = []
    for name in (Path(FENCE).name, Path(MANUAL).name):
        hashes = documents.get(name, {})
        if not hashes.get("source"):
            problems.append(f"{name} 缺少源码摘要")
            continue
        for directory in (".yio", "addons/yio"):
            if hashes.get(directory) != hashes["source"]:
                problems.append(f"{directory}/{name} 的 SHA-256 与源码不一致")
    return problems


def process_exit(report):
    """The exit code of the whole check. 0: everything that was asked for agreed with the promise. 1: some entry did
    not, or a stage that was asked for measured a problem. 2: the check could not finish, because a stage that was
    asked for (the browser, Godot) could not run."""
    stages = report.get("requested", [])
    if any(report.get(stage, {}).get("status") != "measured" for stage in stages):
        return 2
    if installed_doc_problems(report) or any(report[stage].get("problems") for stage in stages):
        return 1
    return int(any(record.get("findings") for record in report["cases"]))


def signature(diagnostics):
    """What an entry concluded, without the ./ that whole-workspace paths carry."""
    return sorted((severity, code, file.removeprefix("./"), line, column) for severity, code, file, line, column, _ in diagnostics)


def findings(case, runs, paths, kept):
    """How the case differs from its expectation. Empty means every entry agreed with the promise."""
    found = []
    for name, (record, diagnostics) in runs.items():
        verdict = outcome(case["kind"], record)
        if verdict in ("legal-rejected", "illegal-passed", "environment", "crashed"):
            found.append(f"{verdict}:{name}")
        elif verdict == "illegal-blocked" and not located(case, diagnostics):
            found.append(f"misplaced:{name}")
        if case.get("warning") and case["warning"] not in record.get("diagnostics", []):
            found.append(f"missing-warning:{name}")
    for whole, single in (("check", "check main"), ("build", "build main")):
        if signature(runs[whole][1]) != signature(runs[single][1]):
            found.append(f"single-whole:{single}")
    # Output written for a page some entry rejected: the build that should have been stopped was not.
    if not kept and any(record["exit"] == 1 for record, _ in runs.values()):
        found.append("output-changed")
    if paths and set(paths.values()) != {"fence"}:
        found.append("path-change")
    return found


def first_message(runs):
    return next((item[5] for _, diagnostics in runs.values() for item in diagnostics if item[0] == "error"), None)


def run_matrix(cli, game, base, selected):
    records = []
    for case in selected:
        try:
            seed(cli, game, base)
            runs, paths, kept = exercise(cli, game, base, case)
        except Exception as error:  # recorded as an environment failure; the other cases still run
            print(f"{case['id']} could not run: {error}", file=sys.stderr, flush=True)
            runs, paths, kept = {name: ({"exit": 2, "error": str(error)[:300]}, []) for name in NAMES}, {}, False
        record = {key: case[key] for key in ("id", "family", "kind", "declaration")}
        for key in ("form", "where", "codes", "note", "reviewed"):
            if case.get(key):
                record[key] = list(case[key]) if isinstance(case[key], tuple) else case[key]
        if case["family"] not in REUSED:
            record["source"] = list(case["source"])
        record["runs"] = {}
        for name, (result, _) in runs.items():
            # A clean pass is its exit code alone; anything else keeps the diagnostics.
            record["runs"][name] = 0 if result["exit"] == 0 and "diagnostics" not in result else result
        if paths:
            record["paths"] = "".join({"legacy": "L", "fence": "F"}.get(paths.get(name), "-") for name in ("build main", "build", "preview main"))
        found = findings(case, runs, paths, kept)
        if found:
            record["findings"] = found
            if case.get("cause"):
                record["cause"] = case["cause"]
            if case["kind"] != "legal":
                record["message"] = first_message(runs)
        records.append(record)
        if case["family"] not in REUSED:
            print(f"{case['id']} {case['kind']:<7} {'; '.join(found) or 'as expected'}", flush=True)
    return records


# 预览与游戏

BUILDS = (("whole", ("build",)), ("single", ("build", "main")))
BUILD_LABELS = {"whole": "整包构建", "single": "单页构建"}
PREVIEWS = (("file", "preview 文件"), ("serve", "--serve 工作台"))
ENTRY_LABELS = {name: name for name in NAMES}
REQUIRED = ("page", "title", "swatch")  # the nodes of the first screen both previews have to measure
MISSING_SPRITE = '<div id="page" style="display:flex"><img src="icons/missing.png" alt="a"></div>'
PAGE_LABELS = {"missing-sprite": "缺图的页面", "control": "对照页"}
CONTROL = "control"  # a page edited between its two builds, so that each artifact shows its own swatch width
CONTROL_WIDTHS = {"whole": 160, "single": 91}


def how_it_ended(code):
    """What an exit status of the CLI means. The CLI documents 0, 1 and 2; any other status is a crash."""
    return {0: "成功", 1: "被围栏拒绝", 2: "命令或环境错误"}.get(code, f"异常退出（退出码 {code}）")


def built_anyway(exits):
    """For a page both builds must reject: the builds that produced a package anyway, in their order. That is the
    deviation, whichever entry it is today; when both refuse there is nothing left to load in the game."""
    return [entry for entry, _ in BUILDS if exits[entry] == 0]


def refusal_problems(subject, exits, labels):
    """For a page every entry must refuse, by the real exit status of each. Exit code 1 is the fence refusing it.
    Nothing else may pass for that: 0 lets the page through, 2 is a command or environment error, any other status
    a crash. Each is a problem of its own."""
    problems = []
    for entry, code in exits.items():
        if code == 1:
            continue
        if code == 0:
            problems.append(f"{subject}：{labels[entry]}放行了它")
        else:
            problems.append(f"{subject}：{labels[entry]}{how_it_ended(code)}，不是拦截")
    return problems


def build_problems(page, exits):
    """What the two builds of one page did wrong, `page` being the row's page. The first screens must build, the
    control page among them; the missing sprite must be refused by both."""
    if page == "missing-sprite":
        return refusal_problems(PAGE_LABELS[page], exits, BUILD_LABELS)
    return [f"{PAGE_LABELS.get(page, page)}：{BUILD_LABELS[entry]}{how_it_ended(code)}，没有产出可加载的页面"
            for entry, code in exits.items() if code != 0]


def launch_problems(row):
    """What one row of the Godot stage got wrong, from the real exit statuses and the readings it keeps."""
    if "illegal_exits" in row:
        problems = refusal_problems(row["page"], row["illegal_exits"], ENTRY_LABELS)
        if not row["illegal_kept_output"]:
            problems.append(f"{row['page']}：非法页改动了构建产物")
        if not row["still_loads"]["loaded"]:
            problems.append(f"{row['page']}：圆角页之后加载失败")
        return problems
    problems = build_problems(row["page"], row["exits"])
    if row["page"] == CONTROL:
        return problems + control_problems(row)
    if row["page"] != "missing-sprite":
        problems += [f"{row['page']}：{label}之后没有加载成功" for entry, label in BUILD_LABELS.items()
                     if row["exits"][entry] == 0 and not (row.get(entry) and row[entry]["loaded"])]
    return problems


def control_problems(row):
    """The control page is edited between its two builds, so each artifact shows its own swatch width. A row that
    shows the other's width was not loading what it claims: the single-page build replaces the entry file that the
    whole-workspace build wrote, so a whole-workspace artifact loaded only after both builds is already gone."""
    problems = []
    for entry, expected in CONTROL_WIDTHS.items():
        found = (row.get(entry) or {}).get("elements", {}).get("swatch")
        width = found[2] if isinstance(found, list) and len(found) == 4 else None
        if width != expected:
            problems.append(f"对照页：{BUILD_LABELS[entry]}之后量到的色块宽是 {width}，应为 {expected}")
    return problems


def missing_measurements(data):
    """The nodes of the first screen one preview entry did not measure. A node counts only with a reading of four
    finite numbers: MEASURE keeps the key and gives null when the element is not in the page at all."""
    if not isinstance(data, dict):
        return list(REQUIRED)
    missing = []
    for key in REQUIRED:
        node = data.get(key)
        box = node.get("rect") if isinstance(node, dict) else None
        if not (isinstance(box, list) and len(box) == 4
                and all(isinstance(value, (int, float)) and not isinstance(value, bool) and math.isfinite(value) for value in box)):
            missing.append(key)
    return missing


def preview_problems(rows):
    """What the two previews left unmeasured: an entry that did not measure the nodes of the first screen."""
    problems = []
    for row in rows:
        for entry, label in PREVIEWS:
            missing = missing_measurements(row[entry])
            if missing:
                why = row[entry].get("error") if isinstance(row[entry], dict) else None
                problems.append(f"{row['page']}：{label}没有量到 {'、'.join(missing)}" + (f"（{why}）" if why else ""))
    return problems


def browser_stage(cli, game, work, variants, declarations, capture):
    """The same first screen in the two previews: the file `yio preview` writes and the served workbench.
    Then what Chromium keeps of each declaration whose place in the fence is open, in a standards-mode page."""
    try:
        from playwright.sync_api import sync_playwright
    except ImportError:
        return {"status": "skipped", "reason": "playwright is not installed"}
    yio(cli, game, "design", str(SIZE[0]), str(SIZE[1]))
    rows, problems = [], []
    with sync_playwright() as playwright:
        browser = playwright.chromium.launch()
        browser_version = browser.version
        for name, source in variants.items():
            (game / "ui/main.html").write_text(source, encoding="utf-8", newline="\n")
            tab = browser.new_page(viewport={"width": SIZE[0], "height": SIZE[1]}, device_scale_factor=1)
            tab.goto(Path(yio(cli, game, "preview", "main")[2]["path"]).as_uri())
            tab.evaluate("document.fonts.ready")
            file = tab.evaluate(MEASURE)
            tab.screenshot(path=str(work / f"{name}-file.png"))
            tab.close()
            started, _, served = yio(cli, game, "preview", "--serve", "--port", "0", "--idle-timeout", "120")
            if started["exit"]:
                serve = {"error": started.get("error", "the workbench did not start")}
            else:
                try:
                    tab = browser.new_page(viewport={"width": 1400, "height": 900}, device_scale_factor=1)
                    tab.goto(served["url"])
                    tab.frame_locator("iframe").first.locator("#swatch").wait_for(state="visible")
                    frame = next(frame for frame in tab.frames if frame != tab.main_frame and frame.locator("#swatch").count())
                    frame.wait_for_function("!!document.querySelector('link[data-yio-preview=base]')?.sheet")
                    frame.evaluate("document.fonts.ready")
                    serve = frame.evaluate(MEASURE)
                    tab.screenshot(path=str(work / f"{name}-serve.png"))
                    tab.close()
                finally:
                    yio(cli, game, "preview", "--stop")
            row = {"page": name, "file": file, "serve": serve}
            for entry, label in PREVIEWS:
                data = row[entry]
                if not missing_measurements(data):
                    problems += geometry_problems(f"{name} {label}", {key: data[key]["rect"] for key in REQUIRED})
            if not missing_measurements(file) and not missing_measurements(serve):
                if any(file[key] != serve[key] for key in (*REQUIRED, "body")):
                    problems.append(f"{name}：两个预览入口的矩形、字体或行高不同")
            if capture and name in ("default", "rounded") and file.get("swatch"):
                row["pixels"] = swatch_pixels(work / f"{name}-file.png", file["swatch"]["rect"])
                problems += pixel_problems(f"{name} Chromium", row["pixels"], name == "rounded")
            rows.append(row)
        tab = browser.new_page()
        tab.set_content('<!doctype html><style>#subject { color: #80b6a0; font-size: 16px; width: 80px; height: 40px; display: flex }</style>'
                        '<div style="display:flex"><div id="subject">x</div></div>')
        reference = {row["declaration"]: row for row in tab.evaluate(REFERENCE, declarations)}
        compat = tab.evaluate("document.compatMode")
        tab.close()
        browser.close()
    return {"status": "measured", "viewport": list(SIZE), "pages": rows, "chromium": browser_version,
            "reference_mode": compat, "reference": reference, "problems": preview_problems(rows) + problems}


_LOAD_CHECK = None


def load_check():
    """tools/load-check.py: the private-desktop launcher, the Godot lookup and the first-screen edit of #34."""
    global _LOAD_CHECK
    if _LOAD_CHECK is None:
        spec = importlib.util.spec_from_file_location("load_check", ROOT / "tools/load-check.py")
        _LOAD_CHECK = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(_LOAD_CHECK)
    return _LOAD_CHECK


def godot_stage(cli, game, work, variants, base, explicit, capture):
    """Load built pages in a real engine. Every launch, headless included, stays on a private desktop."""
    engine = load_check()
    try:
        godot = engine.find_godot(ROOT, None if explicit == "auto" else explicit)
        described = engine.describe_godot(ROOT, godot)
    except Exception as error:
        return {"status": "failed", "reason": str(error)[:300]}
    shutil.copy2(ROOT / "tests/consumer/load_probe.gd", game / "load_probe.gd")
    (game / "main.tscn").write_text('[gd_scene format=3]\n\n[node name="Main" type="Node2D"]\n', encoding="utf-8", newline="\n")
    # The project file tools/load-check.py writes. Without a main scene the engine raises a system alert,
    # which is why nothing may start it outside a private desktop.
    project = game / "project.godot"
    text = project.read_text(encoding="utf-8")
    project.write_text(text.replace("config_version=5\n", 'config_version=5\n\n[application]\n\nconfig/name="Yio Entry Points"\nrun/main_scene="res://main.tscn"\n', 1)
                         + "\n[autoload]\n\nYioLoadProbe=\"*res://load_probe.gd\"\n", encoding="utf-8", newline="\n")

    def launch(name, render=False):
        out, log, request = (work / f"{name}.{suffix}" for suffix in ("json", "log", "request.json"))
        probe = {"scene": "fresh", "path": "res://yio/main.json", "size": list(SIZE), "ids": REQUIRED, "out": out.as_posix()}
        screenshot = work / f"{name}.png"
        if render:
            probe["capture"] = screenshot.as_posix()
        request.write_text(json.dumps(probe), encoding="utf-8")
        flags = ["--rendering-method", "gl_compatibility"] if render else ["--headless"]
        command = [godot, *flags, "--audio-driver", "Dummy", "--resolution", f"{SIZE[0]}x{SIZE[1]}",
                   "--log-file", str(log), "--path", str(game), "--quit-after", "600", "--", request.as_posix()]
        log_text = run_godot(command, work, 180)
        result = json.loads(out.read_text(encoding="utf-8"))
        reading = {"exit": 0, "loaded": result["loaded"], "reason": result.get("reason", ""),
                   "design": result.get("design"), "match_mode": result.get("match_mode"),
                   "elements": {key: [round(v, 1) for v in value["rect"]] for key, value in result["elements"].items()},
                   "errors": [line[:200] for line in log_text.splitlines() if line.startswith(("ERROR:", "SCRIPT ERROR:"))][:3]}
        if render and result["loaded"] and "swatch" in reading["elements"]:
            reading["pixels"] = swatch_pixels(screenshot, reading["elements"]["swatch"])
        return reading

    rows, problems = [], []
    control = base.replace("width: 160px", f"width: {CONTROL_WIDTHS['single']}px")
    if control == base:
        raise CouldNotFinish("the first screen has no 160px swatch any more; the control page needs another difference")
    pages = {**variants, "missing-sprite": MISSING_SPRITE, CONTROL: base}
    for name, source in pages.items():
        (game / "ui/main.html").write_text(source, encoding="utf-8", newline="\n")
        clear_output(game)
        try:
            exits = {}
            row = {"page": name, "exits": exits}
            for entry, command in BUILDS:
                if name == CONTROL and entry == "single":
                    (game / "ui/main.html").write_text(control, encoding="utf-8", newline="\n")
                record = yio(cli, game, *command)[0]
                exits[entry] = record["exit"]
                if record["exit"] not in (0, 1):
                    row.setdefault("errors", {})[entry] = record.get("error", "")
                # Load at once: the next build replaces the entry file this one wrote. The first screens must load
                # after both builds. The missing sprite is the negative, a page both builds must refuse: only a
                # build that produced it anyway leaves something to load in the game.
                if record["exit"] == 0:
                    render = capture and name in ("default", "rounded")
                    reading = row[entry] = launch(f"{name}-{entry}", render)
                    if name in variants:
                        label = f"{name} {BUILD_LABELS[entry]}"
                        problems += geometry_problems(label, reading["elements"])
                        if reading["errors"]:
                            problems.append(f"{label}：{'，'.join(reading['errors'])}")
                        if render:
                            problems += pixel_problems(label, reading.get("pixels", {}), name == "rounded")
            rows.append(row)
        finally:
            (game / "ui/main.html").write_text(base, encoding="utf-8", newline="\n")
    # The last good package must survive a page every entry rejects, whichever builds made it.
    for index, order in enumerate(("whole then single", "whole only")):
        clear_output(game)
        (game / "ui/main.html").write_text(variants["rounded"], encoding="utf-8", newline="\n")
        if yio(cli, game, "build")[0]["exit"]:
            raise CouldNotFinish("the last-good workspace build failed")
        if order == "whole then single":
            if yio(cli, game, "build", "main")[0]["exit"]:
                raise CouldNotFinish("the last-good single-page build failed")
        good = launch(f"good-{index}")
        digest = output_digest(game)
        (game / "ui/main.html").write_text(ILLEGAL, encoding="utf-8", newline="\n")
        exits = {name: yio(cli, game, *command)[0]["exit"] for name, command in ENTRIES}
        after = launch(f"still-{index}")
        if not good["loaded"] or good["elements"] != after["elements"] or good["errors"] or after["errors"]:
            problems.append(f"{order}：错误构建前后的加载结果或布局异常")
        rows.append({"page": f"上一次成功资源（{'先整包后单页' if order == 'whole then single' else '只整包'}构建）", "good": good, "illegal_exits": exits,
                     "illegal_kept_output": output_digest(game) == digest, "previous_sha256": digest, "still_loads": after})
        (game / "ui/main.html").write_text(base, encoding="utf-8", newline="\n")
    resources = []
    if capture:
        from PIL import Image

        clear_output(game)
        sprite = game / "ui/icons/badge.png"
        (game / "ui/main.html").write_text('<div id="page" style="display:flex"><img id="swatch" src="icons/badge.png" alt="badge" '
                                           'style="width:48px;height:48px"></div>', encoding="utf-8")
        for revision, color in enumerate(("338855", "7755aa")):
            if revision:
                # The inherited relative URL resolves where the image declaration consumes it.
                (game / "ui/main.html").write_text('<link rel="stylesheet" href="icons/panel.css">'
                                                   '<div id="page" style="display:flex;--art:url(badge.png)"><div id="swatch"></div></div>',
                                                   encoding="utf-8")
                (game / "ui/icons/panel.css").write_text("#swatch { width:48px; height:48px; "
                                                         "background-image:var(--art); background-size:cover }",
                                                         encoding="utf-8")
            Image.new("RGB", (12, 12), "#" + color).save(sprite)
            if yio(cli, game, "build", "main")[0]["exit"]:
                raise CouldNotFinish("single-page atlas build failed")
            reading = launch(f"single-resource-{revision}", render=True)
            resources.append({"source": "background-image:var(--art)" if revision else "img src",
                              "expected": color, **reading})
            if reading["elements"].get("swatch") != [0, 0, 48, 48]:
                problems.append(f"单页资源第 {revision + 1} 次构建：预期色块矩形 [0,0,48,48]，实测 {reading['elements'].get('swatch')}")
            expected_pixels = dict.fromkeys(("top_left", "top_right", "bottom_left", "bottom_right", "edge", "center"), color)
            if reading.get("pixels") != expected_pixels or reading["errors"]:
                problems.append(f"单页资源第 {revision + 1} 次构建：预期四角、上边及中心均为 {color}，实测 {reading.get('pixels')}，错误 {reading['errors']}")
    # Verify single-page design metadata, failed whole-build rollback, and PCK export of single-page generations.
    publish_checks = {}
    clear_output(game)
    (game / "ui/main.html").write_text(base, encoding="utf-8", newline="\n")
    if yio(cli, game, "design", "320", "200", "fit-width")[0]["exit"]:
        raise CouldNotFinish("setting non-default design failed")
    try:
        design_readings = {}
        for entry, command in BUILDS:
            if yio(cli, game, *command)[0]["exit"]:
                raise CouldNotFinish(f"design parity {entry} build failed")
            reading = design_readings[entry] = launch(f"design-{entry}")
            if reading.get("design") != {"w": 320, "h": 200} or reading.get("match_mode") != "fit-width":
                problems.append(f"非默认设计尺寸 {BUILD_LABELS[entry]}：读到 {reading.get('design')} / {reading.get('match_mode')}")
        publish_checks["design_parity"] = design_readings
    finally:
        yio(cli, game, "design", str(SIZE[0]), str(SIZE[1]), "letterbox")

    clear_output(game)
    (game / "ui/main.html").write_text(base, encoding="utf-8", newline="\n")
    if yio(cli, game, "build")[0]["exit"]:
        raise CouldNotFinish("rollback baseline whole build failed")
    (game / "ui/main.html").write_text(control, encoding="utf-8", newline="\n")
    if yio(cli, game, "build", "main")[0]["exit"]:
        raise CouldNotFinish("rollback single-page build failed")
    before_fail = launch("rollback-before")
    zzz_src = game / "ui/zzz.html"
    zzz_out = game / "yio/zzz.json"
    zzz_src.write_text('<div id="page" style="display:flex"></div>', encoding="utf-8", newline="\n")
    zzz_out.mkdir()
    try:
        failed_whole = yio(cli, game, "build")[0]["exit"]
        after_fail = launch("rollback-after")
    finally:
        if zzz_out.is_dir():
            zzz_out.rmdir()
        else:
            zzz_out.unlink(missing_ok=True)
        zzz_src.unlink(missing_ok=True)
    before_w = (before_fail["elements"].get("swatch") or [None] * 4)[2]
    after_w = (after_fail["elements"].get("swatch") or [None] * 4)[2]
    if failed_whole != 2 or before_w != CONTROL_WIDTHS["single"] or after_w != CONTROL_WIDTHS["single"] or after_fail["errors"]:
        problems.append(f"整包中途写入失败回滚：退出码 {failed_whole}，失败前后宽 {before_w}/{after_w}，预期均为 {CONTROL_WIDTHS['single']}")
    publish_checks["failed_publish_rollback"] = {"exit": failed_whole, "before": before_fail, "after": after_fail}

    descriptor_path = game / "yio/main.json"
    pinned_bytes = descriptor_path.read_bytes()
    pinned = json.loads(pinned_bytes)
    try:
        del pinned["binary"]
        descriptor_path.write_text(json.dumps(pinned), encoding="utf-8")
        formal = launch("pinned-no-compat")
        pinned["resource_generation"] = "invalid-generation"
        descriptor_path.write_text(json.dumps(pinned), encoding="utf-8")
        invalid = launch("pinned-bad-name")
    finally:
        descriptor_path.write_bytes(pinned_bytes)
    publish_checks["descriptor"] = {"without_binary": formal["loaded"], "invalid_reason": invalid["reason"]}
    if not formal["loaded"] or invalid["loaded"] or invalid["reason"] != "invalid generation in res://yio/main.json":
        problems.append(f"单页描述符加载或诊断错误：{publish_checks['descriptor']}")

    generations = game / "yio_resources/generations"
    active = game / "yio_resources/active.json"
    whole_root = game / "yio_resources" / json.loads(active.read_bytes())["root"]
    old = generations / json.loads(pinned_bytes)["resource_generation"]
    (game / "ui/keeper.html").write_text(base, encoding="utf-8")
    if yio(cli, game, "build", "keeper")[0]["exit"] or yio(cli, game, "build", "main")[0]["exit"]:
        raise CouldNotFinish("building two pinned pages failed")
    keeper = generations / json.loads((game / "yio/keeper.json").read_bytes())["resource_generation"]
    current = generations / json.loads(descriptor_path.read_bytes())["resource_generation"]
    retained = {"retired_removed": not old.exists(), "other_page": keeper.is_dir(),
                "current_page": current.is_dir(), "active": whole_root.is_dir()}
    publish_checks["collection"] = retained
    if not all(retained.values()):
        problems.append(f"单页快照回收结果异常：{retained}")

    # Export a PCK right after whole + single-page build and load it from an isolated runner directory.
    preset_platform = "Windows Desktop" if os.name == "nt" else "Linux"
    (game / "export_presets.cfg").write_text(
        f'[preset.0]\nname="Example"\nplatform="{preset_platform}"\nrunnable=true\n'
        'export_filter="all_resources"\ninclude_filter=""\nexclude_filter=""\n[preset.0.options]\n'
        'binary_format/architecture="x86_64"\n',
        encoding="utf-8", newline="\n")
    pck = work / "single-page.pck"
    pck.unlink(missing_ok=True)
    run_godot([godot, "--headless", "--audio-driver", "Dummy", "--path", str(game), "--import", "--frame-delay", "1000"], work, 180)
    export_log = run_godot([godot, "--headless", "--audio-driver", "Dummy", "--path", str(game), "--export-pack", "Example", str(pck)], work, 180)
    if "SCRIPT ERROR" in export_log:
        problems.append("单页导出插件脚本错误")
    pck_runner = work / "pck-runner"
    if pck_runner.exists():
        shutil.rmtree(pck_runner)
    pck_runner.mkdir()
    shutil.copytree(game / "addons", pck_runner / "addons")
    shutil.copy2(ROOT / "tests/consumer/load_probe.gd", pck_runner / "load_probe.gd")
    shutil.copy2(game / "main.tscn", pck_runner / "main.tscn")
    (pck_runner / "project.godot").write_text(
        'config_version=5\n\n[application]\n\nconfig/name="Yio PCK Runner"\nrun/main_scene="res://main.tscn"\n\n'
        '[autoload]\n\nYioLoadProbe="*res://load_probe.gd"\n', encoding="utf-8", newline="\n")
    pck_out, pck_log, pck_req = (work / f"pck-load.{suffix}" for suffix in ("json", "log", "request.json"))
    pck_req.write_text(json.dumps({"scene": "fresh", "path": "res://yio/main.json", "pck": pck.as_posix(),
                                   "size": list(SIZE), "ids": REQUIRED, "out": pck_out.as_posix()}), encoding="utf-8")
    pck_log_text = run_godot([godot, "--headless", "--audio-driver", "Dummy", "--resolution", f"{SIZE[0]}x{SIZE[1]}",
                              "--log-file", str(pck_log), "--path", str(pck_runner), "--quit-after", "600",
                              "--", pck_req.as_posix()], work, 180)
    pck_result = json.loads(pck_out.read_text(encoding="utf-8"))
    pck_w = (pck_result["elements"].get("swatch") or {}).get("rect", [None] * 4)[2]
    pck_errors = [line[:200] for line in pck_log_text.splitlines() if line.startswith(("ERROR:", "SCRIPT ERROR:"))][:3]
    if not pck_result.get("pck_loaded") or not pck_result.get("loaded") or round(pck_w or 0, 1) != CONTROL_WIDTHS["single"] or pck_errors:
        problems.append(f"单页导出 PCK 加载：loaded={pck_result.get('loaded')}，宽 {pck_w}，原因 {pck_result.get('reason')}，错误 {pck_errors}")
    publish_checks["single_page_pck"] = {"pck_loaded": pck_result.get("pck_loaded"), "loaded": pck_result.get("loaded"),
                                         "reason": pck_result.get("reason", ""), "swatch_width": pck_w, "errors": pck_errors}
    if yio(cli, game, "build")[0]["exit"]:
        raise CouldNotFinish("switching pinned pages back to a whole build failed")
    compact = all("previous" not in json.loads(path.read_bytes()) for path in (game / "yio").rglob("*.json"))
    publish_checks["removed_fallbacks"] = compact
    if not compact:
        problems.append("整包成功发布后仍含过渡页面描述符")
    (game / "ui/main.html").write_text(base, encoding="utf-8", newline="\n")
    return {"status": "measured", **described, "launches": rows, "desktop": "private" if os.name == "nt" else "current display",
            "captured": capture, "single_resources": resources, "publish_checks": publish_checks,
            "problems": [problem for row in rows for problem in launch_problems(row)] + problems}


# 汇总


def rect(node):
    """x、y、宽、高 of a measured element: the browser keeps them under "rect", Godot as a list."""
    box = (node["rect"] if isinstance(node, dict) else node) if node else None
    return "—" if not box else "、".join(str(round(value)) for value in box)


def browser_lines(browser):
    if browser.get("status") != "measured":
        return ["", "## 两个预览入口", "", f"未测量（{browser.get('reason', browser.get('status'))}）。"]
    lines = ["", "## 两个预览入口", "",
             f"同一页分别放在 `yio preview main` 写出的文件和 `yio preview --serve` 工作台里，用无头 Chromium 量，视口 {browser['viewport'][0]}×{browser['viewport'][1]}。"
             "矩形依次是 x、y、宽、高。", "",
             "| 页面 | 入口 | 根节点矩形 | 标题矩形 | 正文字体 | 正文行高 |", "| --- | --- | --- | --- | --- | --- |"]
    for row in browser["pages"]:
        for entry, label in PREVIEWS:
            data = row[entry]
            if not isinstance(data, dict) or "error" in data:
                lines.append(f"| {row['page']} | {label} | {data.get('error', '未测量') if isinstance(data, dict) else '未测量'} | | | |")
                continue
            body = data.get("body") or {}
            lines.append(f"| {row['page']} | {label} | {rect(data.get('page'))} | {rect(data.get('title'))} | {body.get('font', '—')} | {body.get('lineHeight', '—')} |")
    return lines + stage_problems(browser)


def stage_problems(stage):
    """What a stage that ran found wrong with the check itself or with the product, when it found something."""
    return ["", "这个阶段测出的问题：", *(f"- {problem}" for problem in stage.get("problems", []))] if stage.get("problems") else []


def godot_lines(godot):
    if godot.get("status") != "measured":
        return ["", "## Godot 实测", "", f"未测（{godot.get('reason')}）。"]
    lines = ["", "## Godot 实测", "",
             f"Godot `{godot['version']}`，{'首屏和圆角页使用真实渲染窗口，其余无窗口加载' if godot.get('captured') else '无窗口加载'}，进程运行在{'独立桌面' if godot.get('desktop') == 'private' else '当前显示环境'}上。"
             "矩形依次是 x、y、宽、高。每一步构建之后立即加载它写出的产物。三个首屏在两种构建之后都应当加载成功；"
             f"缺图的页面是负例，两种构建都应当拒绝它；对照页在两次构建之间被改过，整包产物的色块宽 {CONTROL_WIDTHS['whole']}，"
             f"单页产物的宽 {CONTROL_WIDTHS['single']}，两行各自量到的必须是自己的那个。", "",
             "| 页面 | 入口 | 加载 | 根节点矩形 | 标题矩形 | 色块矩形 | 日志 |", "| --- | --- | --- | --- | --- | --- | --- | --- |"]
    for row in godot["launches"]:
        name = PAGE_LABELS.get(row["page"], row["page"])
        if "good" in row:
            after = row["still_loads"]
            exits = "，".join(f"{entry} {code}" for entry, code in row["illegal_exits"].items())
            lines.append(f"| {name} | 非法页的退出码：{exits}；构建产物{'没有变化' if row['illegal_kept_output'] else '被改动'} | "
                         f"圆角页{'仍可加载' if after['loaded'] else '加载失败'} | {rect(after['elements'].get('page'))} | — | {rect(after['elements'].get('swatch'))} | "
                         f"{'；'.join(after['errors']) or '—'} |")
            continue
        for entry, label in BUILD_LABELS.items():
            data = row.get(entry)
            if not data:
                lines.append(f"| {name} | {label} | {how_it_ended(row['exits'][entry])} | | | | |")
                continue
            elements = data["elements"]
            lines.append(f"| {name} | {label} | {'成功' if data['loaded'] else '失败：' + data['reason']} | {rect(elements.get('page'))} | "
                         f"{rect(elements.get('title'))} | {rect(elements.get('swatch'))} | {'；'.join(data['errors']) or '—'} |")
    checks = godot.get("publish_checks")
    if checks:
        rollback = checks["failed_publish_rollback"]
        widths = [rollback[when]["elements"]["swatch"][2] for when in ("before", "after")]
        exported = checks["single_page_pck"]
        lines += ["", f"整包发布失败退出 {rollback['exit']}，失败前后色块宽分别为 {widths[0]} / {widths[1]} px。"
                  f"独立游戏挂载 PCK 后加载为 {exported['loaded']}，色块宽 {exported['swatch_width']} px。",
                  f"省略兼容字段的加载结果为 {checks['descriptor']['without_binary']}。无效快照的诊断为 `{checks['descriptor']['invalid_reason']}`。"]
    return lines + stage_problems(godot)


def summary(report):
    counts = Counter((name, outcome(record["kind"], record["runs"][name])) for record in report["cases"] for name in NAMES)
    kinds = Counter((record["family"], record["kind"]) for record in report["cases"])
    legal = [record for record in report["cases"] if record["kind"] == "legal"]
    code = process_exit(report)
    lines = ["# 入口核对：同一批正反例过围栏、单页构建和整包构建", "",
             f"被测提交 `{report['source']['commit'][:12]}`，命令行 `{report['cli']['version']}`，SHA-256 `{report['cli']['sha256']}`。"
             f"{len(report['cases'])} 个用例各过 5 个入口，每次从同一份已知可用的构建开始。", "",
             {0: "退出码 0：没有与预期不符的地方。",
              1: "退出码 1：有与预期不符的地方，见下面“与预期不符的地方”和各阶段测出的问题。",
              2: "退出码 2：明确要求的阶段没能运行，见该阶段的说明。"}[code], "",
             "```sh",
             "python tools/catalog/entry_points.py <开发包>/yio.exe <报告目录> --browser --godot"
             + (" --capture" if report.get("capture") else ""),
             "```", "",
             "## 各入口的结论", "",
             "合法用例应当在每个入口通过，非法用例应当在每个入口被拦住并指到源声明。待裁决的写法只记录现状。"
             "环境异常是命令行以退出码 2 结束的运行；执行异常是它以其他状态退出的运行，比如崩溃（101）或被信号终止。两种都不算拦住。", "",
             "| 入口 | " + " | ".join(OUTCOME_NAMES[name] for name in OUTCOMES) + " |",
             "| --- | " + " | ".join("---" for _ in OUTCOMES) + " |"]
    lines += [f"| `{name}` | " + " | ".join(str(counts[name, key]) for key in OUTCOMES) + " |" for name in NAMES]
    lines += ["", "## 用例构成", "", "| 家族 | 合法 | 非法 | 待裁决 | 预期出处（文档，然后是执行它的代码） |", "| --- | --- | --- | --- | --- |"]
    for family, label in FAMILIES.items():
        if source := report["family_sources"].get(family):
            code = source["code"]
            where = "、".join(f"`{item}`" for item in code) if len(code) <= 3 else f"{len(code)} 个代码文件，见 report.json 的 `source`"
            lines.append(f"| {label}（{PREFIX[family]}） | {kinds[family, 'legal']} | {kinds[family, 'illegal']} | {kinds[family, 'ruling']} | "
                         f"{'；'.join(source['documents'])}。执行的代码：{where} |")
    lines += ["", "## 与预期不符的地方", "",
              "同一根因的用例合并成一行。最小输入是那一行第一个用例的写法，完整页面和各入口的诊断见 report.json。", "",
              "| 类型 | 根因 | 用例数 | 涉及的入口 | 首个用例 | 最小输入 |", "| --- | --- | --- | --- | --- | --- |"]
    groups = {}
    for record in report["cases"]:
        for finding in record.get("findings", []):
            kind, _, entry = finding.partition(":")
            groups.setdefault((kind, record.get("cause", record["family"])), []).append((record["id"], entry))
    for (kind, cause), members in sorted(groups.items(), key=lambda item: (-len({identifier for identifier, _ in item[1]}), item[0])):
        ids = sorted({identifier for identifier, _ in members})
        first = next(record for record in report["cases"] if record["id"] == ids[0])
        entries = "，".join(sorted({entry for _, entry in members if entry})) or "—"
        lines.append(f"| {FINDING_NAMES.get(kind, kind)} | `{cause}` | {len(ids)} | {entries} | {ids[0]} | `{first['declaration']}` |")
    if not groups:
        lines.append("| — | — | 0 | — | — | 没有发现偏差 |")
    if docs := installed_doc_problems(report):
        lines += ["", "### 安装文档核对失败", "", *(f"- {problem}" for problem in docs)]
    reviewed = [item for item in report["cases"] if item.get("reviewed")]
    lines += ["", "## #36 登记的待裁决写法" if reviewed else "## 待裁决的写法", "",
              "逐项复核后的预期列在结论栏。已定的合法和越界写法同时计入上方回归。" if reviewed else
              "标准 CSS 里成立、围栏说明没有讲清收不收的写法。这里只记录现状，不计入偏差。", "",
              "Chromium 一列是同一句声明写在标准模式页面里的结果：接受还是整条丢弃，以及该属性的计算值。", "",
              "| 用例 | 写法 | 围栏现状 | Chromium | 结论 |" if reviewed else "| 用例 | 写法 | 围栏现状 | Chromium | 要裁决的事 |",
              "| --- | --- | --- | --- | --- |"]
    reference = report.get("browser", {}).get("reference") or {}
    for record in reviewed or [item for item in report["cases"] if item["kind"] == "ruling"]:
        exits = {name: exit_code(record["runs"][name]) for name in NAMES}
        state = ("全部接受" if set(exits.values()) == {0} else "全部拒绝" if all(value != 0 for value in exits.values())
                 else "各入口不同：" + "，".join(f"{name} {value}" for name, value in exits.items()))
        measured = reference.get(record["declaration"])
        chromium = "未测" if measured is None else ("丢弃" if not measured["kept"] else "接受，" + (measured["computed"][:70] or "—"))
        conclusion = record.get("note") or {"legal": "合法", "illegal": "越界", "ruling": "待裁决"}[record["kind"]]
        lines.append(f"| {record['id']} | `{record['declaration']}` | {state} | {chromium} | {conclusion} |")
    lines += ["", "## 合法用例走的是哪条构建路径", "",
              "路径按三个入口记：单页构建、整包构建、预览。L 是旧编译器能读的页面（旧版 JSON，预览用 preview.css），"
              "F 是二进制页面包（预览用 fence-preview.css）。", "",
              "| 家族 | 全程 L | 全程 F | 入口之间不一致 |", "| --- | --- | --- | --- |"]
    paths = Counter((record["family"], record.get("paths", "")) for record in legal)
    for family, label in FAMILIES.items():
        rows = {code: count for (name, code), count in paths.items() if name == family}
        if rows:
            lines.append(f"| {label} | {rows.get('LLL', 0)} | {rows.get('FFF', 0)} | {sum(count for code, count in rows.items() if code not in ('LLL', 'FFF'))} |")
    mixed = [record for record in legal if record.get("paths") and len(set(record["paths"])) > 1]
    if mixed:
        lines += ["", "入口之间不一致的用例：" + "、".join(f"{record['id']}（{record['paths']}）" for record in mixed) + "。"]
    if "browser" in report:
        lines += browser_lines(report["browser"])
    if "godot" in report:
        lines += godot_lines(report["godot"])
    if report.get("capture"):
        lines += ["", "## 实际帧采样", "", "| 页面 | 入口 | 左上 | 右上 | 左下 | 右下 | 上边 | 中心 |",
                  "| --- | --- | --- | --- | --- | --- | --- | --- |"]
        for row in report.get("browser", {}).get("pages", []) + report.get("godot", {}).get("launches", []):
            readings = {"Chromium": row} if "file" in row else {label: row.get(key) or {} for key, label in BUILD_LABELS.items()}
            for label, data in readings.items():
                if pixels := data.get("pixels"):
                    values = [pixels[key] for key in ("top_left", "top_right", "bottom_left", "bottom_right", "edge", "center")]
                    lines.append(f"| {row['page']} | {label} | " + " | ".join(values) + " |")
        for reading in report.get("godot", {}).get("single_resources", []):
            lines += ["", f"仅单页构建，`{reading['source']}`：精灵中心像素 `{reading.get('pixels', {}).get('center')}`，"
                      f"预期 `{reading['expected']}`。"]
    lines += ["", "## 怎么读", "",
              "- report.json 的 `cases` 里，每条用例有预期出处 `source`（先文档、后代码）、声明位置 `where`、各入口的退出码与诊断 `runs`、"
              "构建路径 `paths`，以及与预期不符的地方 `findings`。",
              "- `output-changed` 表示一个非法页仍然写出了构建产物，通常是某个入口放行了它的构建。",
              "- 重跑指定用例加 `--only R02,V010`；只列用例不运行加 `--list`。驱动的退出码 1 表示有用例与预期不符，或明确要求的阶段测出了问题；"
              "2 表示核对自己没能完成，包括明确要求的阶段没能运行。", ""]
    return "\n".join(lines)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("cli", type=lambda p: Path(p).resolve(), help="yio.exe of a development package, next to its two native libraries")
    parser.add_argument("evidence", type=Path, help="where report.json and summary.md go")
    parser.add_argument("--only", help="comma-separated case ids or id prefixes, for example R02,V010")
    parser.add_argument("--list", action="store_true", help="print the selected cases without running anything")
    parser.add_argument("--browser", action="store_true", help="measure the first screen in both previews (needs Playwright)")
    parser.add_argument("--capture", action="store_true", help="sample four swatch corners, the edge and the center (needs --browser --godot and Pillow)")
    parser.add_argument("--godot", nargs="?", const="auto", default=None,
                        help="load built pages in the standard Godot: a path, or no value for GODOT_BIN, .tools/godot, then PATH")
    args = parser.parse_args()
    if args.capture and not (args.browser and args.godot):
        parser.error("--capture requires --browser and --godot")
    args.evidence.mkdir(parents=True, exist_ok=True)
    work = Path(tempfile.mkdtemp(prefix="yio-entries-")).resolve()
    game = work / "game"
    try:
        return run(args, game, work)
    except CouldNotFinish as error:
        print(f"the check could not finish: {error}", file=sys.stderr)
        return 2
    except Exception:  # anything unexpected also means nothing was measured
        traceback.print_exc()
        return 2
    finally:
        shutil.rmtree(work, ignore_errors=True)


class CouldNotFinish(Exception):
    """The check itself stopped; nothing was measured."""


def run(args, game, work):
    cli = args.cli
    game.mkdir()
    (game / "project.godot").write_text(PROJECT, encoding="utf-8", newline="\n")
    if yio(cli, game, "init")[0]["exit"]:
        raise CouldNotFinish("yio init failed; keep the development package together")
    installed_docs = {}
    for source in (ROOT / "docs/design/fence.md", ROOT / "crates/cli/templates/使用说明.md"):
        copies = {directory: hashlib.sha256((game / directory / source.name).read_bytes()).hexdigest()
                  for directory in (".yio", "addons/yio")}
        installed_docs[source.name] = {"source": hashlib.sha256(source.read_bytes()).hexdigest(), **copies}
    # The atlas and font accepted.py registers, so that its fixtures resolve what they reference.
    (game / "ui/icons").mkdir()
    shutil.copyfile(ROOT / "tests/consumer/assets/moss.png", game / "ui/icons/badge.png")
    shutil.copyfile(ROOT / "examples/showcase/ui/res/fonts/DejaVuSans.ttf", game / "ui/ref.ttf")
    # A 256-pixel atlas holds the one icon; every whole-workspace command re-encodes it.
    for command in (("font", "set", "Reference", "ref.ttf", "--default"), ("atlas", "set", "icons", "--dir", "icons", "--size", "256", "--padding", "2")):
        if yio(cli, game, *command)[0]["exit"]:
            raise CouldNotFinish(f"yio {' '.join(command)} failed")
    base = (game / "ui/main.html").read_text(encoding="utf-8")
    made = cases(base)
    if args.only:
        wanted = [item.strip() for item in args.only.split(",")]
        made = [case for case in made if any(case["id"].startswith(item) for item in wanted)]
    if args.list:
        for case in made:
            print(f"{case['id']} {case['kind']:<7} {case['declaration']}")
        return 0
    print(f"{len(made)} cases through {len(ENTRIES)} entry points", flush=True)
    # The expectation sources of each family; the reused M2 cases share theirs and keep the report small.
    sources = {}
    for case in made:
        buckets = sources.setdefault(case["family"], {"documents": [], "code": []})
        for item, key in zip(case["source"], ("documents", "code")):
            if item not in buckets[key]:
                buckets[key].append(item)
    report = {"schema": 2, "capture": args.capture, "source": load_check().describe_source(ROOT), "cli": {"version": yio(cli, game, "version")[2].get("cli"),
                                                                                "sha256": hashlib.sha256(cli.read_bytes()).hexdigest()},
              "entries": NAMES, "families": FAMILIES, "family_sources": sources, "installed_docs": installed_docs,
              "requested": [stage for stage, asked in (("browser", args.browser), ("godot", args.godot is not None)) if asked],
              "cases": run_matrix(cli, game, base, made)}
    screens = first_screens(base)
    (game / "ui/main.html").write_text(base, encoding="utf-8", newline="\n")

    def write():
        # The repository keeps text files with LF, whatever the platform writes by default.
        (args.evidence / "report.json").write_text(json.dumps(report, ensure_ascii=False, indent=1) + "\n", encoding="utf-8", newline="\n")
        (args.evidence / "summary.md").write_text(summary(report), encoding="utf-8", newline="\n")

    write()  # the matrix is on disk before anything optional can fail
    for stage in report["requested"]:
        try:
            if stage == "browser":
                # Only a declaration can be handed to the browser as one; a selector is not a declaration.
                rulings = [record["declaration"] for record in report["cases"] if record.get("reviewed")
                           and re.match(r"^[-a-z]+\s*:\s*\S", record["declaration"], re.IGNORECASE)]
                report["browser"] = browser_stage(cli, game, work, screens, rulings, args.capture)
                for name in ("file", "serve"):
                    if (work / f"default-{name}.png").is_file():
                        shutil.copy2(work / f"default-{name}.png", args.evidence / f"preview-{name}-default.png")
            else:
                report["godot"] = godot_stage(cli, game, work, screens, base, args.godot, args.capture)
            if args.capture:
                for path in work.glob("rounded-*.png"):
                    shutil.copy2(path, args.evidence / path.name)
        except Exception as error:  # a stage that was asked for and failed is recorded, and fails the check
            report[stage] = {"status": "failed", "reason": f"{type(error).__name__}: {error}"[:300]}
    write()
    counts = Counter(outcome(record["kind"], record["runs"][name]) for record in report["cases"] for name in NAMES)
    deviating = sum(bool(record.get("findings")) for record in report["cases"])
    code = process_exit(report)
    print(f"report: {args.evidence / 'summary.md'}")
    print(f"{deviating} of {len(report['cases'])} cases differ from the promise; legal rejected {counts['legal-rejected']}, "
          f"illegal passed {counts['illegal-passed']}, environment {counts['environment']}, crashed {counts['crashed']}; "
          f"requested stages {report['requested']}; exit {code}")
    for problem in installed_doc_problems(report):
        print(problem)
    for stage in report["requested"]:
        for problem in report.get(stage, {}).get("problems", []):
            print(f"{stage}: {problem}")
    return code


if __name__ == "__main__":
    sys.exit(main())
