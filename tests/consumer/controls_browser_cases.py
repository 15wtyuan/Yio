def check_number_steps(field):
    field.evaluate("""e => {
        e.removeAttribute('aria-valuemin');
        e.removeAttribute('aria-valuemax');
        e.setAttribute('data-step', '0.1');
        e.setAttribute('aria-valuenow', '5');
    }""")
    field.evaluate("e => e.setAttribute('aria-valuemax', '100')")
    bounded = field.text_content()
    assert bounded == "5"
    steps = []
    for start, expected in (("5", ("5.1", "5.2")), ("0.1", ("0.2", "0.3"))):
        field.evaluate("(e, value) => e.setAttribute('aria-valuenow', value)", start)
        for value in expected:
            field.press("ArrowUp")
            steps.append(field.text_content())
            assert steps[-1] == value
    field.evaluate("e => e.setAttribute('aria-valuenow', '5.00')")
    field.evaluate("e => e.setAttribute('aria-valuemax', '100')")
    assert field.text_content() == "5.00"
    field.evaluate("e => e.setAttribute('aria-valuemin', '5.05')")
    assert field.text_content() == "5.05"
    field.evaluate("e => { e.removeAttribute('aria-valuemin'); e.setAttribute('aria-valuenow', '5'); }")
    field.press("End")
    field.press("e")
    field.evaluate("e => e.setAttribute('aria-valuemax', '10')")
    partial = field.text_content()
    assert partial == "5e"
    return {"bounded": bounded, "steps": steps, "partial": partial}


def check_dynamic_controls(page):
    page.evaluate("""() => {
        const mount = document.querySelector('#mount');
        mount.classList.add('testing');
        const group = document.querySelector('#late-controls').content.firstElementChild.cloneNode(true);
        window.addedEvents = {inputs:0, changes:0, toggles:0};
        const slider = group.querySelector('[role=slider]');
        slider.addEventListener('input', () => addedEvents.inputs++);
        slider.addEventListener('change', () => addedEvents.changes++);
        group.querySelector('[role=switch]').addEventListener('change', () => addedEvents.toggles++);
        mount.append(group);
    }""")
    group = page.locator("#mount > .late-row")
    slider = group.locator("[role=slider]")
    switch = group.locator("[role=switch]")
    bar = group.locator("[role=progressbar]")
    indeterminate = bar.get_attribute("aria-indeterminate") == "true"
    initial = int(slider.get_attribute("aria-valuenow"))
    assert indeterminate and initial == 0
    observed = []
    checked = []
    for count, (x, value) in enumerate(((67, "34"), (101, "51"), (81, "41")), start=1):
        if count == 2:
            page.evaluate("wireControls(); wireControls()")
        if count == 3:
            group.evaluate("e => { const mount = e.parentNode; e.remove(); mount.append(e); }")
        slider.click(position={"x": x, "y": 5})
        switch.click()
        assert slider.get_attribute("aria-valuenow") == value
        checked.append(switch.get_attribute("aria-checked") == "true")
        assert checked[-1] == (count % 2 == 1)
        events = page.evaluate("addedEvents")
        assert events == {"inputs": count, "changes": count, "toggles": count}, events
        observed.append(int(value))
    def drag():
        track = slider.bounding_box()
        y = track["y"] + track["height"] / 2
        page.mouse.move(track["x"] + 67, y)
        page.mouse.down()
        pressed = float(slider.get_attribute("aria-valuenow"))
        page.mouse.move(track["x"] + 101, y)
        moved = float(slider.get_attribute("aria-valuenow"))
        page.mouse.up()
        return [pressed, moved]

    stepped_drag = drag()
    slider.evaluate("e => e.setAttribute('data-step', '0')")
    continuous_drag = drag()
    events = page.evaluate("addedEvents")
    assert stepped_drag == [34, 51] and continuous_drag == [33.5, 50.5]
    assert events == {"inputs": 7, "changes": 5, "toggles": 3}
    bar.evaluate("e => e.setAttribute('aria-valuenow', '63')")
    fill = group.locator("[data-slot=fill]").evaluate("e => e.offsetWidth")
    assert fill == 63
    group.evaluate("e => e.remove()")
    page.locator("#mount").evaluate("e => e.classList.remove('testing')")
    return {"initial": initial, "indeterminate": indeterminate, "values": observed,
            "checkedStates": checked, "steppedDrag": stepped_drag, "continuousDrag": continuous_drag,
            "fill": fill, **events}


def check_attribute_selectors(page):
    states = page.evaluate("""() => {
      const byId = id => document.getElementById(id);
      const read = () => [...byId('attribute-probes').children].map(node => Math.round(parseFloat(getComputedStyle(node).letterSpacing) * 100));
      const fresh = byId('class-missing'), spaced = byId('class-spaced');
      const disabled = byId('disabled-source'), enabled = byId('disabled-missing');
      const focus = byId('tab-missing'), drag = byId('drag-missing');
      const initial = read();
      spaced.classList.toggle('hot', true);
      const forced = read()[6];
      fresh.classList.remove('hot');
      spaced.classList.add('hot');
      disabled.disabled = true;
      enabled.disabled = true;
      focus.tabIndex = -1;
      drag.draggable = false;
      const reflected = read();
      fresh.classList.add('hot');
      disabled.disabled = false;
      enabled.disabled = false;
      focus.tabIndex = 0;
      drag.draggable = true;
      const changed = read();
      fresh.classList.remove('hot');
      const removed = read();
      fresh.classList.replace('missing', 'hot');
      const missing = read()[3];
      fresh.classList.toggle('hot');
      fresh.classList.replace('hot', 'cold');
      fresh.classList.replace('cold', 'hot');
      return {initial, forced, reflected, changed, removed, missing, replaced:read()[3]};
    }""")
    assert states["initial"] == [3,1,2, 1,4,3,2, 3,1,2, 1,3,4,5, 3,4,1, 3,4]
    assert (states["forced"], states["missing"], states["replaced"]) == (2, 4, 3)
    return states
