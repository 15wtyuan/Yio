extends Node

var game
var stage
var report := {}
var frames: String

func _ready() -> void:
	run.call_deferred()

func settle() -> void:
	for i in 3:
		await get_tree().process_frame

func key(code: Key, pressed: bool, shift := false, unicode := 0) -> void:
	var event := InputEventKey.new()
	event.keycode = code
	event.pressed = pressed
	event.shift_pressed = shift
	event.unicode = unicode
	get_viewport().push_input(event, true)

func activate(id: String) -> bool:
	var node = stage.page_root().find(id)
	if game.stages and game.stages.overlay.accepts_input:
		node = game.stages.overlay.page_root().find("overlay-" + id)
	if node == null:
		return false
	node.focus()
	await settle()
	if not node.focused:
		return false
	key(KEY_ENTER, true)
	key(KEY_ENTER, false)
	await settle()
	return true

func point(id: String, offset = null) -> Vector2:
	var rect: Rect2 = stage.element(id).rect
	var design: Vector2 = rect.get_center() if offset == null else rect.position + Vector2(offset[0], offset[1])
	return stage.design_to_local(design)

func pointer(pos: Vector2, button: MouseButton, pressed: bool) -> void:
	var event := InputEventMouseButton.new()
	event.button_index = button
	event.button_mask = MOUSE_BUTTON_MASK_LEFT if pressed and button == MOUSE_BUTTON_LEFT else 0
	event.position = pos
	event.pressed = pressed
	get_viewport().push_input(event, true)

func action(step: Dictionary) -> void:
	if step.has("mouse"):
		var m: Array = step.mouse
		var location := point(m[1], m.slice(2))
		var motion := InputEventMouseMotion.new()
		motion.position = location
		get_viewport().push_input(motion, true)
		if m[0] == "down" or m[0] == "up":
			pointer(location, MOUSE_BUTTON_LEFT, m[0] == "down")
	if step.has("click") or step.has("tap"):
		var pos := point(step.click) if step.has("click") else point(step.tap[0], step.tap.slice(1))
		if step.has("click") and not get_viewport().get_visible_rect().has_point(pos):
			await activate(step.click)
		else:
			if game.current == "H01":
				var motion := InputEventMouseMotion.new()
				motion.position = pos
				get_viewport().push_input(motion, true)
				await settle()
			pointer(pos, MOUSE_BUTTON_LEFT, true)
			pointer(pos, MOUSE_BUTTON_LEFT, false)
	if step.has("key"):
		var name_: String = step.key[0]
		var codes := {"Enter": KEY_ENTER, "Tab": KEY_TAB, "Space": KEY_SPACE, "Backspace": KEY_BACKSPACE,
			"ArrowLeft": KEY_LEFT, "ArrowRight": KEY_RIGHT, "ArrowDown": KEY_DOWN, "ArrowUp": KEY_UP}
		key(codes.get(name_, OS.find_keycode_from_string(name_)), step.key[1], step.key.size() > 2 and step.key[2])
	if step.has("text_input"):
		for letter in step.text_input:
			key(KEY_NONE, true, false, letter.unicode_at(0))
	if step.has("touch"):
		var t: Array = step.touch
		if t[0] == "move":
			var drag := InputEventScreenDrag.new()
			drag.position = point(t[1], t.slice(2))
			get_viewport().push_input(drag, true)
		else:
			var touch := InputEventScreenTouch.new()
			touch.position = point(t[1], t.slice(2))
			touch.pressed = t[0] == "start"
			touch.canceled = t[0] == "cancel"
			get_viewport().push_input(touch, true)
	if step.has("wheel"):
		var count := int(step.wheel[1])
		var button := MOUSE_BUTTON_WHEEL_DOWN if count > 0 else MOUSE_BUTTON_WHEEL_UP
		var pos := point(step.wheel[0])
		for i in absi(count):
			pointer(pos, button, true)
			pointer(pos, button, false)
	await settle()
	for i in ceili(step.get("wait_ms", 0) * 0.06):
		await get_tree().process_frame

func observe(checks: Array, index: int) -> Array:
	await RenderingServer.frame_post_draw
	var image := get_viewport().get_texture().get_image()
	image.save_png(frames.path_join("%s-%d.png" % [game.current, index]))
	var observations := []
	for p: Dictionary in checks:
		var reading := {}
		var node = stage.page_root()
		var scope = p.get("scope", [])
		for ancestor in ([scope] if scope is String else scope):
			node = node.find(ancestor) if node else null
		if not p.get("pageRoot", false):
			node = node.find(p.id) if node else null
		if node:
			var rect: Rect2 = node.rect
			if p.has("ink"):
				reading.inkRect = [rect.position.x, rect.position.y, rect.end.x, rect.end.y]
			if p.has("size"):
				reading.size = [rect.size.x, rect.size.y]
			if p.has("relative"):
				var rel: Vector2 = rect.position - stage.element(p.relative).rect.position
				reading.pos = [rel.x, rel.y]
			if p.has("text"):
				reading.text = stage.element(p.id).get("text", "")
			if p.has("focus"):
				reading.focus = stage.focused_node.id if stage.focused_node else ""
			if p.has("at"):
				var xy: Vector2i = Vector2i(stage.design_to_local(rect.position + Vector2(p.at[0], p.at[1])))
				if Rect2i(Vector2i.ZERO, image.get_size()).has_point(xy):
					reading.color = image.get_pixelv(xy).to_html(false)
		observations.append(reading)
	return observations

func interaction_state(id: String) -> Dictionary:
	var root = stage.page_root()
	var focused = stage.focused_node
	var data := {"focus": focused.id if focused else "", "scroll": [root.scroll_position.x, root.scroll_position.y]}
	if id in ["I02", "I09"]:
		var editors := {}
		for name_ in (["limited", "sample", "locked"] if id == "I02" else ["mask", "memo"]):
			var editor = root.find(name_)
			editors[name_] = {"value": editor.value, "selection": [editor.selection.x, editor.selection.y],
				"composition": editor.composition}
		data.editors = editors
	elif id in ["L05", "L09"]:
		var rail = root.find("rail")
		data.rail = [rail.scroll_position.x, rail.scroll_position.y, rail.page_index]
	elif id == "C03":
		var inventory = game.controls
		var visible := []
		for row in inventory.visible_rows():
			visible.append({"index": row.index, "label": row.query(preload("res://addons/yio/nodes.gd").Text)[0].text,
				"top": row.rect.position.y - inventory.pane.rect.position.y, "picked": row.has_class("picked")})
		data.list = {"count": inventory.list.item_count, "slots": inventory.live_instances(),
			"reused": inventory.reused, "selected": inventory.selected, "visible": visible}
	elif id == "H01":
		var upper = game.stages.overlay
		data.overlay_accepts_input = upper.accepts_input
		data.overlay_focus = upper.focused_node.id if upper.focused_node else ""
		data.scene_bindings = stage.resource_counts().world_bindings
	elif id in ["C04", "C05"]:
		data.ticks = game.controls.gauge_ticks()
	elif id == "C06":
		data.ticks = game.controls.ticks
	return data

func short_atlas_grace() -> Dictionary:
	var image = stage.page_root().find("image-only-b")
	var grace: float = stage.assets.atlas_idle_seconds
	stage.assets.atlas_idle_seconds = 1.0 / 120.0
	var counts := {"before": stage.assets.resident_pages()}
	# Change visibility inside the stage tick so the next process_frame observes its first hidden frame.
	await get_tree().process_frame
	stage.call_next_frame(func(): image.set_class("off", true))
	await get_tree().process_frame
	counts.first_hidden_frame = stage.assets.resident_pages()
	await get_tree().process_frame
	counts.next_frame = stage.assets.resident_pages()
	stage.assets.atlas_idle_seconds = grace
	image.set_class("off", false)
	await get_tree().process_frame
	counts.reshown = stage.assets.resident_pages()
	return counts

func run() -> void:
	game = get_tree().current_scene
	stage = game.get_node("Stage")
	frames = OS.get_cmdline_user_args()[0].path_join("godot")
	DirAccess.make_dir_recursive_absolute(frames)
	var plan: Dictionary = JSON.parse_string(FileAccess.get_file_as_string("res://plan.json"))
	for id: String in plan:
		var home = stage.page_root()
		await activate("group-" + id.left(1))
		var entered := await activate("open-" + id)
		var row := {"entered": entered and game.current == id, "home_released": not home.is_live()}
		report[id] = row
		if not row.entered:
			break
		var states := []
		if id == "E07":
			row.cache = []
		if id == "H02":
			row.projection = []
		for step: Dictionary in plan[id]:
			await action(step)
			if id == "E05" or id == "E08":
				while (game.performance.profile if id == "E05" else game.performance.comparison).is_empty():
					await get_tree().process_frame
				row.get_or_add("engineering", []).append((game.performance.profile if id == "E05" else game.performance.comparison).duplicate(true))
			states.append(await observe(step.checks, states.size()))
			row.get_or_add("interaction", []).append(interaction_state(id))
			if id == "H02":
				var xy: Vector2 = stage.page_root().find("world-pin").rect.position
				row.projection.append({"x": xy.x, "y": xy.y, "bindings": stage.resource_counts().world_bindings})
			if id == "E07":
				var immediate: Dictionary = stage.resource_counts()
				for frame in 54:
					await get_tree().process_frame
				row.cache.append({"after_input": immediate, "after_900ms": stage.resource_counts()})
		if id == "E07":
			row.short_grace = await short_atlas_grace()
		row.states = states
		row.resources_before_return = stage.resource_counts()
		if id == "E04":
			row.device = {}
			for field in ["platform", "host", "window", "package", "life"]:
				row.device[field] = stage.element("device-" + field).text
		var page = stage.page_root()
		var returned := await activate("open-home")
		row.returned = returned and game.current == "home"
		row.page_released = not page.is_live()
		row.resources_after_return = stage.resource_counts()
		if not row.returned:
			break
	print("YIO_BEHAVIOR ", JSON.stringify(report))
	get_tree().quit()
