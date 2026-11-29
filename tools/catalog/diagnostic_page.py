from html import escape
import json


def museum_page(cases):
    cards = []
    for i, (code, case) in enumerate(sorted(cases.items())):
        check = case["commands"]["check"]
        build = case["commands"]["build"]
        diagnostic = check["matched"][0]
        file = diagnostic["file"].removeprefix("./")
        inputs = dict(case["files"])
        if case["manifest_overrides"]:
            inputs["yio.workspace.json"] = json.dumps(case["manifest_overrides"], ensure_ascii=False, separators=(", ", ": "))
        if case["assets"]:
            inputs.update(case["assets"])
        source = inputs.get(file, next(iter(inputs.values())))
        if code in {"ConfigInvalid", "AtlasImageOverflow", "SpriteAtlasConflict", "FontFileMissing"}:
            source = inputs["yio.workspace.json"]
        level = "警告" if diagnostic["severity"] == "warning" else "阻断"
        message = diagnostic["message"].splitlines()[0]
        cards.append(f'''    <div class="diagnostic{' shown' if i == 0 else ''}" id="case-{code}">
      <div class="kind">{level} · check {check['exit']} / build {build['exit']}</div><div class="path">{escape(file)} · {diagnostic['line']} 行 {diagnostic['column']} 列</div>
      <div class="source-input">{escape(source)}</div><div class="result">{escape(message)}</div>
    </div>''')
    return '''<!DOCTYPE html><html lang="zh"><head><meta charset="utf-8"><title>E01 · 诊断码实录</title>
<link rel="stylesheet" href="museum.css"><style>
  .diagnostic { display:none; flex-direction:column; gap:10px; }
  .diagnostic.shown { display:flex; }
  .kind { color:#f4bd54; }
  .path { color:#bdd3c8; }
  .source-input { padding:8px; background-color:#364b59; }
  .result { color:#ffffff; }
  .tools { display:flex; flex-direction:row; flex-wrap:wrap; align-items:center; gap:8px; padding:0 28px 12px; }
  .query { width:230px; height:36px; padding:0 8px; background-color:#ffffff; color:#20342f; border:1px solid #8a9d8c; }
</style></head><body><div class="sheet">
  <div class="mast"><button class="link" id="open-E01">返回构建诊断</button><span class="folio">工程验收 / E01</span></div>
  <div class="intro"><div class="heading">诊断码实录</div><div class="caption">每条来自独立工作区的一次 check 和一次 build。退出码 0 表示通过，1 表示阻断。</div></div>
  <div class="tools"><input type="text" class="query" id="diagnostic-query" placeholder="按诊断码检索"><button class="link" id="previous-code">上一条</button><button class="link" id="next-code">下一条</button></div>
  <div class="work"><span id="position">1 / 50 · AtlasImageOverflow</span>
''' + "\n".join(cards) + '''
  </div><div class="notes"><div>卡片摘录来源声明和 CLI 诊断的首行。工程报告 E01-codes.json 保留所有输入、资源来源、完整消息及两条命令的退出码。</div><div class="source">tools/catalog/diagnostic_codes.py</div></div>
</div></body></html>
'''
