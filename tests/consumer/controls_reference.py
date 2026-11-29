import argparse
import json
from pathlib import Path
from playwright.sync_api import sync_playwright
from controls_browser_cases import check_attribute_selectors, check_dynamic_controls, check_number_steps

p=argparse.ArgumentParser()
p.add_argument("preview",type=Path)
p.add_argument("out",type=Path)
p.add_argument("--browser")
a=p.parse_args()
with sync_playwright() as play:
    browser=play.chromium.launch(executable_path=a.browser)
    page=browser.new_page(viewport={"width":320,"height":180})
    page.goto(a.preview.resolve().as_uri())
    page.evaluate("document.fonts.ready")
    panels = lambda: page.locator("[role=tabpanel]").evaluate_all("panels => panels.map(p => getComputedStyle(p).display)")
    first_panels = panels()
    tab_stops = lambda: page.locator('[role=tab]').evaluate_all("tabs => tabs.map(t => Math.round(parseFloat(getComputedStyle(t).letterSpacing) * 100))")
    first_stops = tab_stops()
    attributes = check_attribute_selectors(page)
    first_label = page.locator("#choice-label").text_content()
    first_value = page.locator("#option1").get_attribute("value")
    page.eval_on_selector("#action","e=>{window.clicks=0;e.onclick=()=>window.clicks++}")
    page.click("#action")
    page.eval_on_selector("#action","e=>{e.disabled=true;e.click()}")
    page.fill("#field","A")
    page.fill("#memo","B\nC")
    page.press("#count","ArrowUp")
    page.evaluate("""() => {
       document.querySelector('#volume').classList.add('skin');
       const p=document.querySelector('#progress');p.classList.add('skin');p.setAttribute('aria-valuenow','65');
    }""")
    page.locator("#volume").click(position={"x":75,"y":5})
    for id in ("sound","r2","t2"):page.click("#"+id)
    second_panels = panels()
    second_stops = tab_stops()
    page.locator("#t2").evaluate("tab => tab.tabIndex = -1")
    tab_api = [tab_stops()]
    for tab in ("#t1", "#t2"):
        page.locator(tab).click()
        tab_api.append(tab_stops())
    page.click("#t1")
    restored_panels = panels()
    for id in ("t2","branch-row","combo","option2"):page.click("#"+id)
    state=page.evaluate("""() => {
      const e=id=>document.getElementById(id), n=id=>Number(e(id).getAttribute('aria-valuenow'));
      return {clicks,disabled:e('action').disabled,field:e('field').value,memo:e('memo').value,
        number:n('count'),slider:n('volume'),progress:n('progress'),fill:e('fill').offsetWidth,
        sound:e('sound').getAttribute('aria-checked')==='true',
        radio:e('r2').getAttribute('aria-checked')==='true'&&e('r1').getAttribute('aria-checked')==='false',
        tab:e('t2').getAttribute('aria-selected')==='true'?1:0,expanded:e('branch').getAttribute('aria-expanded')==='true',
        combo:e('option2').getAttribute('aria-selected')==='true'?1:0,skinned:getComputedStyle(e('thumb')).backgroundColor==='rgb(238, 169, 100)'};
    }""")
    state["panels"] = [first_panels, second_panels, restored_panels]
    state["tabStops"] = [first_stops, second_stops]
    assert state["tabStops"] == [[3,4],[4,3]]
    assert tab_api == [[4,4],[3,4],[4,3]]
    state["tabApi"] = tab_api
    state["attributes"] = attributes
    assert state["panels"] == [["block","none"],["none","flex"],["block","none"]]
    option_value = page.locator("#option2").evaluate("e => new Option(e.textContent).value")
    state["dropdown"] = {"firstLabel": first_label, "firstValue": first_value,
                         "secondLabel": page.locator("#choice-label").text_content(),
                         "secondValue": option_value, "optionValue": option_value}
    state["decimalField"] = check_number_steps(page.locator("#count"))
    state["mounted"] = check_dynamic_controls(page)
    dialog = page.locator("#attribute-dialog")
    read_stop = lambda: dialog.evaluate("e => Math.round(parseFloat(getComputedStyle(e).letterSpacing) * 100)")
    dialog_stop = [read_stop()]
    page.locator("#attribute-opener").click()
    dialog_stop.append(read_stop())
    page.keyboard.press("Escape")
    dialog_stop.append(read_stop())
    assert dialog_stop == [1,4,4]
    state["dialogStop"] = dialog_stop
    ref=json.loads((a.out/"godot.json").read_text(encoding="utf-8"))
    assert state.keys() == ref.keys()
    for field, expected in state.items():
        assert expected == ref[field], (field, expected, ref[field])
    assert page.locator("#p2").is_visible() and not page.locator("#p1").is_visible()
    page.screenshot(path=a.out/"browser.png")
    (a.out/"browser.json").write_text(json.dumps(state,indent=2),encoding="utf-8")
    browser.close()
