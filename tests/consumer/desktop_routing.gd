extends Node

const Stage := preload("res://addons/yio/stage.tscn")
const PointerInput := preload("res://addons/yio/pointer_input.gd")
const HUD := "res://yio/museum/HUD.json"
var world: Array = []
var pointers: Array = []
var keys: Array = []
var stage

func _unhandled_input(event: InputEvent) -> void:
	if event is InputEventMouseButton:
		world.append([event.button_index, event.pressed])
	elif event is InputEventKey:
		world.append([event.keycode, event.pressed])

func frames() -> void:
	for i in 4:
		await get_tree().process_frame

func point(node) -> Vector2:
	return stage.get_global_transform_with_canvas() * stage.design_to_local(node.rect.get_center())

func motion(pos: Vector2, mask := 0) -> void:
	var event := InputEventMouseMotion.new()
	event.position = pos
	event.button_mask = mask
	get_viewport().push_input(event, true)

func button(pos: Vector2, index: MouseButton, pressed: bool, mask: int = 0, factor := 1.0) -> void:
	var event := InputEventMouseButton.new()
	event.position = pos
	event.button_index = index
	event.button_mask = mask
	event.pressed = pressed
	event.factor = factor
	get_viewport().push_input(event, true)

func key(code: Key, unicode := 0, ctrl := false, alt := false) -> void:
	for down in [true, false]:
		var event := InputEventKey.new()
		event.keycode = code
		event.unicode = unicode if down else 0
		event.ctrl_pressed = ctrl
		event.alt_pressed = alt
		event.pressed = down
		get_viewport().push_input(event)

func run(control: Control) -> Dictionary:
	stage = control
	get_window().content_scale_factor = 1.0
	stage.set_safe_insets(Vector4.ZERO)
	stage.load_page(HUD)
	await frames()
	var root = stage.page_root()
	var fire = root.find("fire")
	fire.pointer_event.connect(func(gesture, _target, _pos, contact, which):
		if gesture in ["enter", "leave", "down", "up", "click"]:
			pointers.append([gesture, contact, which]))
	var game_focus := Control.new()
	game_focus.focus_mode = Control.FOCUS_ALL
	game_focus.mouse_filter = Control.MOUSE_FILTER_IGNORE
	add_child(game_focus)
	game_focus.grab_focus()
	var blank := Vector2(800, 500)
	motion(blank)
	for index in [MOUSE_BUTTON_LEFT, MOUSE_BUTTON_RIGHT, MOUSE_BUTTON_WHEEL_DOWN]:
		button(blank, index, true)
		button(blank, index, false)
	var result := {"blank": world.duplicate(), "keptGameFocus": game_focus.has_focus()}
	world.clear()
	var pos := point(fire)
	motion(pos)
	await frames()
	pointers.clear()
	button(pos, MOUSE_BUTTON_LEFT, true, MOUSE_BUTTON_MASK_LEFT)
	button(pos, MOUSE_BUTTON_RIGHT, true, MOUSE_BUTTON_MASK_LEFT | MOUSE_BUTTON_MASK_RIGHT)
	button(pos, MOUSE_BUTTON_RIGHT, false, MOUSE_BUTTON_MASK_LEFT)
	button(pos, MOUSE_BUTTON_LEFT, false)
	await frames()
	result.chord = pointers.duplicate()
	pointers.clear()
	stage.notification(NOTIFICATION_WM_MOUSE_EXIT)
	stage.mouse_exited.emit()
	await frames()
	result.leave = pointers.duplicate()
	pointers.clear()
	motion(pos)
	button(pos, MOUSE_BUTTON_MIDDLE, true, MOUSE_BUTTON_MASK_MIDDLE)
	stage.notification(NOTIFICATION_APPLICATION_FOCUS_OUT)
	await frames()
	result.cancel = pointers.duplicate()
	stage.notification(NOTIFICATION_APPLICATION_FOCUS_IN)
	button(pos, MOUSE_BUTTON_MIDDLE, false)

	world.clear()
	motion(pos)
	button(pos, MOUSE_BUTTON_LEFT, true, MOUSE_BUTTON_MASK_LEFT)
	motion(blank, MOUSE_BUTTON_MASK_LEFT)
	button(blank, MOUSE_BUTTON_LEFT, false)
	await frames()
	result.dragToWorld = world.duplicate()
	world.clear()
	pointers.clear()
	var touch := InputEventScreenTouch.new()
	touch.index = 5
	touch.position = pos
	touch.pressed = true
	get_viewport().push_input(touch, true)
	button(pos, MOUSE_BUTTON_RIGHT, true, MOUSE_BUTTON_MASK_RIGHT)
	button(pos, MOUSE_BUTTON_RIGHT, false)
	touch.pressed = false
	touch.canceled = true
	get_viewport().push_input(touch, true)
	await frames()
	result.touchEdges = pointers.filter(func(e): return e[0] in ["down", "up", "click"])
	result.touchToWorld = world.duplicate()

	var locked = root.find("locked")
	locked.focus()
	locked.selection = Vector2i(0, 4)
	world.clear()
	key(KEY_C, 0, true)
	key(KEY_LEFT)
	key(KEY_ESCAPE)
	result.readonlyCopy = DisplayServer.clipboard_get() == "copy"
	result.escapeBlurred = not locked.focused
	root.find("slider").focus()
	var thumb = root.find("thumb")
	var before: float = thumb.rect.position.x
	key(KEY_RIGHT)
	result.sliderAdvanced = thumb.rect.position.x > before
	root.find("radio-a").focus()
	key(KEY_RIGHT)
	result.radioMoved = root.find("radio-b").focused
	root.find("tab-a").focus()
	key(KEY_RIGHT)
	result.tabMoved = root.find("tab-b").focused
	root.find("combo").focus()
	key(KEY_DOWN)
	key(KEY_DOWN)
	key(KEY_ENTER)
	result.dropdownLabel = root.find("label").text
	result.escapedKeys = world.duplicate()

	var editor = root.find("edit")
	editor.focus()
	editor.key_event.connect(func(pressed, code, _mods): keys.append([code, pressed]))
	key(KEY_SHIFT)
	key(KEY_CTRL)
	key(KEY_F2)
	key(KEY_7)
	result.gameKeys = keys.duplicate()
	editor.selection = Vector2i(1, 2)
	stage.set_preedit("ni")
	key(KEY_N, 110)
	result.physicalPreedit = [editor.value, editor.composition]
	key(KEY_UNKNOWN, 0x4f60)
	key(KEY_E, 0xe9, false, true)
	result.commitAndAlt = [editor.value, editor.composition]
	var pane = root.find("pane")
	for i in 2:
		button(point(pane), MOUSE_BUTTON_WHEEL_DOWN, true, 0, 0.2)
	await get_tree().create_timer(0.6).timeout
	result.wheelY = pane.scroll_position.y

	var area := Control.new()
	add_child(area)
	area.position = Vector2(20, 30)
	area.scale = Vector2(2, 2)
	area.size = Vector2(200, 120)
	var window := get_window()
	var original := window.position
	window.position = Vector2i(90, 60)
	await frames()
	var screen := Rect2(Vector2(window.position) + Vector2(60, 70), Vector2(80, 40))
	var safe := PointerInput.new().display_area_local(area, screen)
	result.safe = [safe.position.x, safe.position.y, safe.size.x, safe.size.y]
	window.position = original
	var detached = Stage.instantiate()
	result.detachedLoad = detached.load_page(HUD)
	add_child(detached)
	detached.page_root().find("edit").focus()
	await frames()
	remove_child(detached)
	detached.close_page()
	result.closedFocusMode = detached.focus_mode
	detached.free()
	stage.close_page()
	return result
