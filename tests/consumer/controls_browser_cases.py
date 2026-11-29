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
