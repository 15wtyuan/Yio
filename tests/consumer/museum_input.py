import json


def browser_inputs(page, url, directory):
    page.goto(url, wait_until="networkidle")
    field = page.locator("#limited")
    memo = page.locator("#sample")
    result = {}

    def record(state):
        page.locator("#inspect-input").click()
        result[state] = dict(text=field.input_value(), memo=memo.input_value(),
                             reading=page.locator("#input-reading").text_content())

    record("initial")
    field.focus()
    page.keyboard.insert_text("😀")
    page.keyboard.insert_text("A")
    record("full")
    field.press("ControlOrMeta+a")
    page.keyboard.insert_text("中")
    record("replaced")
    page.locator("#locked").press("X")
    page.locator("#variant").click()
    record("narrow")
    memo.focus()
    memo.evaluate("e=>e.setSelectionRange(e.value.length,e.value.length)")
    ime = page.context.new_cdp_session(page)
    ime.send("Input.imeSetComposition", {"text": "ni", "selectionStart": 2, "selectionEnd": 2})
    ime.send("Input.insertText", {"text": "你"})
    record("candidate")
    memo.focus()
    memo.evaluate("e=>e.setSelectionRange(e.value.length,e.value.length)")
    memo.press("Enter")
    record("newline")
    page.screenshot(path=directory / "I02.png")
    page.locator("#reset").click()
    record("reset")
    original_size = page.viewport_size
    page.set_viewport_size({"width": 960, "height": 436})
    scroll = page.locator(".sheet").evaluate("e => {e.scrollTop=e.scrollHeight; return e.scrollTop}")
    assert scroll >= 48, scroll
    box = memo.bounding_box()
    page.mouse.click(box["x"] + 200, box["y"] + 44)
    page.keyboard.insert_text("你")
    record("scrolled-candidate")
    page.screenshot(path=directory / "I02-scrolled.png")
    page.set_viewport_size(original_size)
    (directory / "I02.json").write_text(json.dumps(result, ensure_ascii=False, indent=2), encoding="utf-8")


def expected_inputs():
    initial = "一行较长的文字，缩窄后会自然折行。\n第二行保留。"
    expected = {}
    for state, text, memo in [
        ("initial", "", initial), ("full", "😀", initial), ("replaced", "中", initial),
        ("narrow", "中", initial), ("candidate", "中", initial + "你"),
        ("newline", "中", initial + "你\n"), ("reset", "", initial),
        ("scrolled-candidate", "", initial + "你"),
    ]:
        length = len(text.encode("utf-16-le")) // 2
        breaks = memo.count("\n")
        expected[state] = dict(text=text, memo=memo, reading=f"单行长度 {length}　手动换行 {breaks}　只读值 校对本")
    return expected


def compare_inputs(directory, common):
    expected = expected_inputs()
    report = dict(common, specimen="I02", expected=expected)
    for engine, folder in [("godot", "godot"), ("chromium", "browser")]:
        found = json.loads((directory / folder / "I02.json").read_text(encoding="utf-8"))
        if found != expected:
            raise AssertionError(f"{engine} input results: {found!r} (expected {expected!r})")
        report[engine] = dict(common[engine], observed=found)
    (directory / "I02.json").write_text(json.dumps(report, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
