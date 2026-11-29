def check_number_steps(field):
    field.evaluate("""e => {
        e.removeAttribute('aria-valuemin');
        e.removeAttribute('aria-valuemax');
        e.setAttribute('data-step', '0.1');
        e.setAttribute('aria-valuenow', '5');
    }""")
    for start, expected in (("5", ("5.1", "5.2")), ("0.1", ("0.2", "0.3"))):
        field.evaluate("(e, value) => e.setAttribute('aria-valuenow', value)", start)
        for value in expected:
            field.press("ArrowUp")
            assert field.text_content() == value
    field.evaluate("e => e.setAttribute('aria-valuenow', '5.00')")
    field.evaluate("e => e.setAttribute('aria-valuemax', '100')")
    assert field.text_content() == "5.00"
    field.evaluate("e => e.setAttribute('aria-valuemin', '5.05')")
    assert field.text_content() == "5.05"
    field.evaluate("e => e.setAttribute('aria-valuenow', '5e')")
    field.evaluate("e => e.setAttribute('aria-valuemax', '10')")
    assert field.text_content() == "5e"


def check_dynamic_controls(page):
    page.evaluate("""() => {
        const group = document.createElement('div');
        group.id = 'added-controls';
        group.style.cssText = 'position:fixed;left:0;top:0;z-index:99';
        group.innerHTML = `<div role="slider" style="position:relative;width:200px;height:20px">
            <div data-slot="thumb"></div></div><div role="switch" style="width:50px;height:20px"></div>
            <div role="progressbar" style="width:100px;height:20px"><div data-slot="fill"></div></div>`;
        window.addedEvents = {input:0, change:0, toggle:0};
        const slider = group.querySelector('[role=slider]');
        slider.addEventListener('input', () => addedEvents.input++);
        slider.addEventListener('change', () => addedEvents.change++);
        group.querySelector('[role=switch]').addEventListener('change', () => addedEvents.toggle++);
        document.body.append(group);
    }""")
    group = page.locator("#added-controls")
    slider = group.locator("[role=slider]")
    switch = group.locator("[role=switch]")
    bar = group.locator("[role=progressbar]")
    assert bar.get_attribute("aria-indeterminate") == "true"
    observed = []
    for count, (x, value) in enumerate(((67, "34"), (101, "51"), (81, "41")), start=1):
        if count == 2:
            page.evaluate("wireControls(); wireControls()")
        if count == 3:
            group.evaluate("e => { e.remove(); document.body.append(e); }")
        slider.click(position={"x": x, "y": 5})
        switch.click()
        assert slider.get_attribute("aria-valuenow") == value
        assert switch.get_attribute("aria-checked") == str(count % 2 == 1).lower()
        events = page.evaluate("addedEvents")
        assert events == {"input": count, "change": count, "toggle": count}, events
        observed.append(int(value))
    bar.evaluate("e => e.setAttribute('aria-valuenow', '63')")
    assert group.locator("[data-slot=fill]").evaluate("e => e.offsetWidth") == 63
    group.evaluate("e => e.remove()")
    return observed
