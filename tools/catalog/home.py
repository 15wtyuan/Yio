"""Generate the museum directory and its searchable terms from the M2 fence table."""

import csv
import re
import shlex
from html import escape, unescape
from pathlib import Path

HERE = Path(__file__).resolve().parent
MUSEUM = HERE.parents[1] / "examples/museum/ui/museum"
GROUPS = {
    "S": ("结构与样式","结构"), "L": ("布局与适配","布局"),
    "P": ("图像与绘制","绘制"), "T": ("文字与字体","文字"),
    "I": ("输入与控件","输入"), "A": ("动画与合成","动画"),
    "C": ("组件与动态数据","组件"), "H": ("宿主与世界 UI","宿主"),
    "E": ("工程验收","工程"),
}


def records(name):
    with (HERE / name).open(encoding="utf-8", newline="") as source:
        yield from csv.DictReader(source, delimiter="\t")


def render():
    terms = {r["id"]: [r["title"], r["legacy"]] for r in records("specimens.tsv")}
    for row in records("coverage.tsv"):
        for value in shlex.split(row["members"]):
            terms[row["id"]].append(value)
    groups = {}
    for page in sorted(MUSEUM.glob("[A-Z][0-9][0-9].html")):
        title = re.search(r"<title[^>]*>(.*?)</title>", page.read_text(encoding="utf-8")).group(1)
        name = unescape(title.partition("·")[-1]).strip()
        groups.setdefault(page.stem[0], []).append((page.stem, name))
    lines = ['''<!DOCTYPE html>
<html lang="zh"><head><meta charset="utf-8"><title>Yio · 能力标本馆</title>
  <link rel="stylesheet" href="museum.css">
</head><body>
  <div class="sheet">
    <div class="mast"><span class="brand">Yio 标本馆</span><span class="folio">游戏 UI  /  M2</span></div>
    <div class="intro"><div class="heading">能力目录</div><div class="caption">选择标本，在浏览器与游戏中重复同一组操作。</div></div>
    <div class="lookup"><input type="text" id="search" placeholder="搜索编号、能力或 CSS 属性"></div>
    <div class="filters">
      <button id="group-all" class="filter chosen">全部</button>''']
    for key, (_, short) in GROUPS.items():
        if key in groups:
            lines.append(f'      <button id="group-{key}" class="filter">{short}</button>')
    lines.extend(['''    </div>
    <div class="review-bar"><span>本轮人工验收</span><button class="review chosen" id="status-all">全部记录</button><button class="review" id="status-pending">待验</button><button class="review" id="status-difference">有差异</button><button class="review" id="status-pass">通过</button><span id="matches"></span></div>
    <div id="last-review" class="review-bar"><span id="last-name"></span><button class="review" id="mark-pass">标为通过</button><button class="review" id="mark-difference">标记差异</button><button class="review" id="mark-pending">清除标记</button></div>
    <div class="catalog">'''])
    for key, (title, _) in GROUPS.items():
        if key not in groups:
            continue
        lines += [f'      <div id="family-{key}" class="family">', f'        <div class="group">{title}</div>']
        for id_, name in groups[key]:
            index = escape(" ".join(dict.fromkeys([id_,name]+terms.get(id_, []))))
            lines.append(f'        <button class="entry" id="open-{id_}"><span class="number">{id_}</span>'
                         f'<span class="entry-name">{escape(name)}</span><span id="mark-{id_}">待验</span>'
                         f'<span id="terms-{id_}" hidden>{index}</span></button>')
        lines.append('      </div>')
    lines += ['    </div>', '  </div>', '</body></html>']
    return "\n".join(lines) + "\n"


if __name__ == "__main__":
    (MUSEUM / "home.html").write_text(render(), encoding="utf-8")
