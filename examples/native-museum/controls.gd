extends RefCounted

const UI := preload("res://addons/yio/nodes.gd")
const CURSOR_LABELS := {UI.CursorIntent.ARROW: "箭头", UI.CursorIntent.HAND: "手形", UI.CursorIntent.HIDDEN: "自绘"}
var stage
var root
var changes := {}
var motion := ""
var grab := Vector2.ZERO
var origin := Vector2.ZERO
var stop_route := false
var cursor_position := Vector2.ZERO

func bind(host, page: String) -> void:
	stage = host
	root = host.page_root()
	match page:
		"I03": bind_numbers()
		"I04": bind_choices()
		"I05":
			root.find("tree").selection_changed.connect(func(_item): root.find("selections").text = str(bump("tree")))
			button("read-tabs", read_tabs)
		"I06": bind_gestures()
		"I08": bind_cursor()
		"I10": bind_motion()
		"I11": bind_tree()
		"I12": bind_drag()

func button(id: String, callback: Callable) -> void:
	root.find(id).clicked.connect(callback)

func bump(id: String) -> int:
	changes[id] = changes.get(id, 0) + 1
	return changes[id]

func read_slider(_value: float, kind: String) -> void:
	bump(kind)
	root.find("slide-reading").text = "%d / 变化 %d / 提交 %d" % [
		root.find("slider").value, changes.get("change", 0), changes.get("commit", 0)]

func read_meter() -> void:
	var meter = root.find("progress")
	root.find("meter-reading").text = "不定态" if meter.is_indeterminate else "%d / 100" % meter.value

func bind_numbers() -> void:
	var slider = root.find("slider")
	slider.value_changed.connect(read_slider.bind("change"))
	slider.change_committed.connect(read_slider.bind("commit"))
	for pair in [["number", "number-reading"], ["locked-number", "locked-reading"], ["short-number", "short-reading"]]:
		root.find(pair[0]).value_changed.connect(func(value: float):
			root.find(pair[1]).text = "%s / 变化 %d" % ["空或未完成" if is_nan(value) else str(value).trim_suffix(".0"), bump(pair[0])])
	var meter = root.find("progress")
	for pair in [["above-max", 130], ["below-min", -30]]:
		button(pair[0], func():
			meter.value = pair[1]
			read_meter())
	button("pending", func():
		meter.is_indeterminate = not meter.is_indeterminate
		root.find("sample").classes.toggle("pending")
		read_meter())
	var offset = root.find("offset-meter")
	button("change-min", func():
		offset.min_value = 0 if offset.min_value == 500 else 500
		root.find("offset-reading").text = "600 / 1000 · 起点 %d" % offset.min_value)

func bind_choices() -> void:
	root.find("sound").checked_changed.connect(func(checked: bool):
		root.find("switch-reading").text = "%s / %d" % ["开" if checked else "关", bump("toggle")])
	for item in root.query(UI.RadioButton):
		item.checked_changed.connect(func(_checked):
			root.find("radio-reading").text = "%s / %s / %d" % [item.name, item.id, bump("radio")])
	button("select-east", func():
		var east = root.find("east")
		east.is_checked = true
		root.find("radio-reading").text = "%s / %s / %d" % [east.name, east.id, changes.get("radio", 0)])
	var combo = root.find("color")
	combo.selection_changed.connect(func(index: int, value: String):
		var option = root.find(["mint", "sealed", "coral"][index])
		if option.selected and option.value == value:
			root.find("choice-reading").text = "%d / %s / %d" % [option.index, option.value, bump("choice")])

func read_tabs() -> void:
	var selected := PackedStringArray()
	for tab in root.query(UI.Tab):
		if tab.selected:
			selected.append(tab.text_content)
	root.find("tab-reading").text = " / ".join(selected)

func bind_tree() -> void:
	var tree = root.find("branches")
	var branches = tree.query(UI.YioTreeItem).filter(func(item): return item.is_branch)
	var read := func():
		var selected = tree.selected_item
		root.find("tree-reading").text = "展开 %d / %d　选中 %s · %d 层" % [
			branches.filter(func(item): return item.expanded).size(), branches.size(), selected.id, selected.level]
	for branch in branches:
		branch.expanded_changed.connect(func(expanded: bool):
			root.find("tree-event").text = "%s · %d 层 · %s" % [branch.id, branch.level, "展开" if expanded else "收起"]
			read.call())
	tree.selection_changed.connect(func(_item): read.call())
	button("expand-all", func():
		tree.expand_all()
		read.call())
	button("collapse-all", func():
		tree.collapse_all()
		read.call())
	read.call()

func bind_gestures() -> void:
	var pad = root.find("pad")
	for kind in ["down", "up", "click", "long_press", "drag_start", "drag_end"]:
		pad.on(kind, func(event):
			bump(kind)
			match kind:
				"down": pad.set_pointer_capture(event.data.contact)
				"long_press": pad.cancel_click(event.data.contact)
			var paint := str({"click": "tapped", "long_press": "held", "drag_end": "dragged"}.get(kind, ""))
			if not paint.is_empty():
				for css in ["tapped", "held", "dragged"]:
					pad.set_class(css, paint == css)
			root.find("events").text = "按下 %d　释放 %d　点击 %d" % [
				changes.get("down", 0), changes.get("up", 0), changes.get("click", 0)]
			root.find("motion").text = "长按 %d　开始 %d　结束 %d" % [
				changes.get("long_press", 0), changes.get("drag_start", 0), changes.get("drag_end", 0)])
	for kind in ["key_down", "key_up"]:
		pad.on(kind, func(_event):
			bump(kind)
			root.find("keys").text = "按键 %d　松键 %d" % [changes.get("key_down", 0), changes.get("key_up", 0)])

func bind_motion() -> void:
	var meter = root.find("meter")
	var fill = root.find("fill")
	var animate := func(target, duration):
		meter.animate_value(target, duration)
		root.find("motion-target").text = "目标 %d" % meter.value
	button("run", func():
		meter.value = meter.min_value
		motion = "out"
		root.find("motion-state").text = "向上限移动"
		animate.call(100, 1.2))
	button("upper", func():
		motion = ""
		root.find("motion-state").text = "改往上限"
		animate.call(100, .45))
	root.on_update(func(_dt):
		if motion == "out" and fill.rect.size.x >= 96 and fill.rect.size.x < 240:
			motion = "back"
			root.find("motion-state").text = "越过四成，正在折返"
			animate.call(-100, .45)
		elif motion == "back" and fill.rect.size.x == 0:
			motion = ""
			root.find("motion-state").text = "从中段折返，已到下限")

func bind_drag() -> void:
	var token = root.find("token")
	var surface = root.find("surface")
	var read := func():
		root.find("drag-reading").text = "拖动%s　开始 %d　结束 %d　释放 %d" % [
			"开" if token.draggable else "关", changes.get("drag_start", 0), changes.get("drag_end", 0), changes.get("up", 0)]
	token.down.connect(func(pos, contact, _button):
		grab = surface.geometry.global_to_local(pos)
		origin = token.transform.position
		token.set_pointer_capture(contact))
	for kind in ["drag_start", "drag_end", "up"]:
		token.connect(kind, func(_pos, _contact, _button):
			bump(kind)
			read.call())
	token.drag_move.connect(func(pos: Vector2, _contact, _button):
		var local: Vector2 = surface.geometry.global_to_local(pos)
		token.transform.position = origin + local - grab
		var error: Vector2 = (surface.geometry.local_to_global(local) - pos).abs()
		root.find("coordinates").text = "舞台 %d,%d　板内 %d,%d　往返误差 %dpx" % [
			roundi(pos.x), roundi(pos.y), roundi(local.x), roundi(local.y), ceili(maxf(error.x, error.y) - .0001)])
	button("switch-drag", func():
		token.draggable = not token.draggable
		read.call())
	var route = root.find("route")
	var child = root.find("child")
	var reading = root.find("route-reading")
	route.on("click", func(_event): reading.text = "父捕获", true)
	child.on("click", func(event):
		reading.text += " / 目标 " + event.current_target.id
		if stop_route:
			event.stop_propagation())
	route.on("click", func(_event): reading.text += " / 父冒泡")
	child.focus_in.connect(func(): root.find("focus-reading").text = "焦点进入子按钮")
	child.focus_out.connect(func(): root.find("focus-reading").text = "焦点离开子按钮")
	button("switch-route", func():
		stop_route = not stop_route
		reading.text = "子项阻断开" if stop_route else "子项阻断关")

func bind_cursor() -> void:
	var zone = root.find("custom-zone")
	var mark = root.find("cursor-mark")
	var original_mode := Input.mouse_mode
	var original_shape: int = stage.mouse_default_cursor_shape
	root.on_update(func(_delta):
		var intent: UI.CursorIntent = stage.cursor_intent
		var hidden := intent == UI.CursorIntent.HIDDEN
		if hidden:
			mark.transform.position = zone.geometry.global_to_local(cursor_position) - Vector2(4, 4)
		if intent == changes.get("cursor"):
			return
		changes.cursor = intent
		root.find("cursor-reading").text = CURSOR_LABELS[intent]
		mark.set_class("shown", hidden)
		stage.mouse_default_cursor_shape = Control.CURSOR_POINTING_HAND if intent == UI.CursorIntent.HAND else Control.CURSOR_ARROW
		Input.mouse_mode = Input.MOUSE_MODE_HIDDEN if hidden else original_mode)
	root.released.connect(func():
		Input.mouse_mode = original_mode
		stage.mouse_default_cursor_shape = original_shape)
