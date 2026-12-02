extends Node

const Stage := preload("res://addons/yio/stage.tscn")
var stage
var folder: String
var serial := 0
var page: String
var ids: Array
var events: Array = []
var busy := false
var native_line := LineEdit.new()

func _ready() -> void:
	get_window().window_input.connect(func(e: InputEvent):
		if e is InputEventKey:
			print("XIMTRACE window ", Time.get_ticks_msec(), " ", JSON.stringify([e.pressed,e.keycode,e.physical_keycode,e.unicode])))
	folder = OS.get_cmdline_user_args()[0]
	stage = Stage.instantiate()
	stage.page_path = ""
	add_child(stage)
	load_specimen("I02")
	native_line.position = Vector2(730, 530)
	native_line.size = Vector2(140, 40)
	add_child(native_line)
	native_line.text_changed.connect(func(value): print("XIMTRACE native_text ", Time.get_ticks_msec(), " ",value))
	save_reply({ "hwnd": DisplayServer.window_get_native_handle(DisplayServer.WINDOW_HANDLE) })

func load_specimen(name_: String) -> void:
	page = name_
	stage.load_page("res://yio/museum/%s.json" % page)
	ids = {"I02": ["limited", "sample", "locked"], "L05": ["short", "long", "rail"], "I07": ["launch", "background", "cancel", "confirm"]}[page]
	events.clear()
	for id: String in ids:
		var node = stage.page_root().find(id)
		if page == "I02":
			node.value_changed.connect(func(value): events.append([id, "value", value]))
			node.submitted.connect(func(value): events.append([id, "submitted", value]))
			node.key_event.connect(func(pressed, code, modifiers): events.append([id, "key", pressed, code, modifiers]))
			node.focus_changed.connect(func(active): events.append([id, "focus", active]))
		if page == "L05":
			node.scrolled.connect(func(pos, delta): events.append([id, "scroll", vec(pos), vec(delta)]))
			node.page_changed.connect(func(index): events.append([id, "page", index]))
		if page == "I07":
			node.clicked.connect(func(): events.append([id, "clicked"]))
			node.pointer_event.connect(trace_pointer.bind(id))
	if page == "L05":
		var tip = stage.page_root().find("snap-offset")
		for id: String in ["sample", "short", "long"]:
			var port = stage.page_root().find(id)
			port.pointer_event.connect(func(gesture, target, _pos, _contact, _button):
				if gesture in ["enter", "leave"]:
					events.append([id, gesture, target == port])
					if gesture == "enter":
						tip.text = id)
	stage.page_root().pointer_event.connect(trace_pointer.bind("root"))

func trace_pointer(gesture, target, position_, contact, button, observer) -> void:
	if gesture in ["click", "down", "up", "cancel"]:
		var name_ = "descendant"
		for id: String in ids:
			if stage.page_root().find(id) == target:
				name_ = id
				break
		events.append([observer, gesture, name_, vec(position_), contact, button])

func vec(v) -> Array:
	return [v.x, v.y]

func snapshot() -> Dictionary:
	var result := {}
	for id: String in ids:
		var node = stage.page_root().find(id)
		var local_point: Vector2 = stage.design_to_local(node.rect.get_center())
		var point: Vector2 = stage.get_viewport().get_screen_transform() * stage.get_global_transform_with_canvas() * local_point
		var readout := {"client": vec(point.round()), "center": vec(node.rect.get_center()), "focus": node.focused}
		if page == "I02":
			readout.merge({"value": node.value, "selection": vec(node.selection), "composition": node.composition})
		elif page == "L05":
			readout.merge({"scroll": vec(node.scroll_position), "page": node.page_index})
		result[id] = readout
	var report := {"fields": result, "stageSize": vec(stage.size), "screenScale": vec(get_viewport().get_screen_transform().get_scale()), "events": events.duplicate(), "displayPreedit": DisplayServer.ime_get_text()}
	report.time = Time.get_ticks_msec()
	report.native = [native_line.text, native_line.has_focus(), native_line.caret_column]
	if page == "L05":
		report["hoverTip"] = stage.page_root().find("snap-offset").text
	return report

func save_reply(data: Dictionary) -> void:
	var target := folder.path_join("reply%d.json" % serial)
	var stream := FileAccess.open(target + ".tmp", FileAccess.WRITE)
	stream.store_string(JSON.stringify(data))
	stream.close()
	var error := DirAccess.rename_absolute(target + ".tmp", target)
	if error != OK:
		push_error("Writing %s: %s" % [target, error_string(error)])

func _process(_delta: float) -> void:
	var path := folder.path_join("cmd%d.json" % (serial + 1))
	if busy or not FileAccess.file_exists(path):
		return
	# A Windows rename can become visible before the new file is readable.
	var stream := FileAccess.open(path, FileAccess.READ)
	if stream == null:
		return
	var command_text := stream.get_as_text()
	stream.close()
	if command_text.is_empty():
		return
	var parsed: Variant = JSON.parse_string(command_text)
	if not parsed is Dictionary:
		push_error("Invalid replay command in %s" % path)
		get_tree().quit(1)
		return
	var cmd: Dictionary = parsed
	busy = true
	serial += 1
	match cmd.op:
		"routing":
			var probe = preload("res://routing.gd").new()
			add_child(probe)
			save_reply(await probe.run(stage))
			probe.queue_free()
			busy = false
			return
		"load":
			load_specimen(cmd.page)
		"seed":
			var node = stage.page_root().find(cmd.id)
			node.value = cmd.value
			node.selection = Vector2i(int(cmd.selection[0]), int(cmd.selection[1]))
		"clipboard_equals":
			var contents := DisplayServer.clipboard_get()
			save_reply({"matches": contents.replace("\r\n", "\n") == cmd.expected, "windowsNewline": contents.contains("\r\n")})
			busy = false
			return
		"preedit":
			stage.set_preedit(cmd.text, cmd.text.length())
		"transform":
			stage.set_adapt_mode("letterbox")
			get_window().content_scale_factor = 1.15
			stage.set_safe_insets(Vector4(72, 36, 12, 10))
		"touch":
			var node = stage.page_root().find(cmd.id)
			var anchor: Vector2 = node.rect.position + Vector2(cmd.xy[0], cmd.xy[1])
			var pos: Vector2 = stage.get_global_transform_with_canvas() * stage.design_to_local(anchor)
			var event: InputEvent
			if cmd.phase == "move":
				event = InputEventScreenDrag.new()
			else:
				event = InputEventScreenTouch.new()
				event.pressed = cmd.phase == "down"
				event.canceled = cmd.phase == "cancel"
			event.index = 5
			event.position = pos
			get_viewport().push_input(event, true)
		"quit":
			save_reply({})
			get_tree().quit()
			return
	# Observe signals drained from the Rust stage on a later frame.
	for frame in 4:
		await get_tree().process_frame
	save_reply(snapshot())
	busy = false
