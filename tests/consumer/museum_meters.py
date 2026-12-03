import json


def verify_meter_comparison(page, evidence, native_states=None):
    if native_states is None:
        page.locator("#open-home").click()
        page.locator("#open-E08").click()
        native_states = json.loads((evidence / "E08.json").read_bytes())
    page.wait_for_function("document.querySelectorAll('#stress-bench .bar').length === 500")
    states = []
    for native in native_states:
        if native["action"] != "initial":
            page.locator("#"+native["action"]).click()
        if native["visible"] == 500:
            movement = page.locator("#stress-bench").evaluate("""async bench => {
                const bars = bench.querySelectorAll('.bar'), even = [], odd = [];
                for (let i=0; i<32; i++) {
                    await new Promise(resolve => requestAnimationFrame(resolve));
                    even.push(bars[0].getBoundingClientRect().x);
                    odd.push(bars[1].getBoundingClientRect().x);
                }
                return [even,odd].map(xs => Math.max(...xs)-Math.min(...xs)>1);
            }""")
            assert movement == [native["follows"] > 0, native["follows"] == 500], (native,movement)
        page.wait_for_function("document.querySelector('#meter-time').textContent.includes('120 帧')", timeout=14000)
        label = f"显示 {native['visible']} / 跟随 {native['follows']}"
        reading = page.locator("#meter-time").inner_text()
        assert reading.startswith(label), (reading,label)
        assert page.locator("#stress-bench .bar").count() == 500
        assert page.locator("#stress-bench .bar:visible").count() == native["visible"]
        states.append({"timing":reading,"previous":page.locator("#meter-prev").inner_text(),
                       "action":native["action"],"visible":page.locator("#stress-bench .bar:visible").count(),
                       "movement":movement if native["visible"] == 500 else None})
    (evidence/"E08-browser.json").write_text(json.dumps(states,ensure_ascii=False,indent=2),encoding="utf-8")
    return states
