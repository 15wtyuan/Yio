extends RefCounted

enum { DOWN, UP, MOVE, CANCEL, LEAVE }
const MODES := {"letterbox": 0, "fit-width": 1, "fit-height": 2}
const BUTTONS := {MOUSE_BUTTON_LEFT: 0, MOUSE_BUTTON_MIDDLE: 1, MOUSE_BUTTON_RIGHT: 2}
const WHEELS := {
	MOUSE_BUTTON_WHEEL_UP: Vector2.DOWN, MOUSE_BUTTON_WHEEL_DOWN: Vector2.UP,
	MOUSE_BUTTON_WHEEL_LEFT: Vector2.RIGHT, MOUSE_BUTTON_WHEEL_RIGHT: Vector2.LEFT,
}

var transform := Transform2D.IDENTITY
var layout_transform := Transform2D.IDENTITY
var _touches: Dictionary[int, Vector2] = {}
var _mouse_buttons: Array[int] = []
var _mouse_position := Vector2.ZERO
var _mouse_inside := false
var _mode := ""
var _insets := Vector4.ZERO
var _custom_insets := false
var _size := Vector2.ZERO
var _safe := Rect2()
var _root_size := Vector2.ONE

func reset() -> void:
	_touches.clear()
	_mouse_buttons.clear()
	_mouse_inside = false
	_size = Vector2.ZERO
	transform = Transform2D.IDENTITY
	layout_transform = Transform2D.IDENTITY

func set_safe_insets(insets: Vector4) -> bool:
	if not insets.is_finite() or insets != insets.max(Vector4.ZERO):
		return false
	_insets = insets
	_custom_insets = true
	return true

func use_display_safe_area() -> void:
	_custom_insets = false

func set_adapt_mode(mode: String) -> bool:
	if not MODES.has(mode):
		return false
	_mode = mode
	_size = Vector2.ZERO
	return true

func _safe_area(stage: Control) -> Rect2:
	var full := Rect2(Vector2.ZERO, stage.size)
	var safe := full
	if _custom_insets:
		safe = full.grow_individual(-_insets.x, -_insets.y, -_insets.z, -_insets.w)
	elif OS.has_feature("mobile") and stage.is_inside_tree():
		safe = display_area_local(stage, Rect2(DisplayServer.get_display_safe_area()))
	return safe if safe.has_area() else full

func display_area_local(stage: Control, screen_area: Rect2) -> Rect2:
	var window := stage.get_window()
	var client := screen_area.intersection(Rect2(window.position, window.size))
	if not client.has_area():
		return Rect2()
	client.position -= Vector2(window.position)
	var to_client := stage.get_viewport().get_screen_transform() * stage.get_global_transform_with_canvas()
	return Rect2(Vector2.ZERO, stage.size).intersection(to_client.affine_inverse() * client)

func layout(stage: Control, document: RefCounted, manifest: Dictionary) -> Vector2:
	var size := stage.size
	if size.x <= 0.0 or size.y <= 0.0:
		return _root_size
	var safe := _safe_area(stage)
	if size != _size or safe != _safe:
		var design: Dictionary = manifest.get("design", {})
		var design_size := Vector2(design.get("w", size.x), design.get("h", size.y))
		var mode: String = manifest.get("match_mode", "letterbox") if _mode.is_empty() else _mode
		var mapping: Dictionary = document.configure_viewport(design_size, size, safe, MODES.get(mode, 0))
		layout_transform = mapping.transform
		transform = layout_transform
		_root_size = mapping.root_size
		_size = size
		_safe = safe
	return _root_size

func leave_mouse(document: RefCounted) -> void:
	if _mouse_inside:
		document.pointer_input(_mouse_position, LEAVE, -1, 0)
		_mouse_inside = false

func _cancel_mouse(document: RefCounted) -> void:
	for button in _mouse_buttons:
		document.pointer_input(_mouse_position, CANCEL, -1, button)
	_mouse_buttons.clear()
	leave_mouse(document)

func cancel(document: RefCounted) -> void:
	_cancel_mouse(document)
	for id: int in _touches:
		document.pointer_input(_touches[id], CANCEL, id, 0)
	_touches.clear()

func suppresses_mouse(event: InputEvent) -> bool:
	return event is InputEventMouse and (event.device == InputEvent.DEVICE_ID_EMULATION or not _touches.is_empty())

func handle(document: RefCounted, event: InputEvent) -> bool:
	if event.device == InputEvent.DEVICE_ID_EMULATION:
		return false
	if not (event is InputEventMouse or event is InputEventScreenTouch or event is InputEventScreenDrag):
		return false
	var point: Vector2 = transform.affine_inverse() * event.position
	if event is InputEventMouse:
		_mouse_position = point
		if _mouse_buttons.is_empty() and not document.is_ui_at(point):
			leave_mouse(document)
			return false
		_mouse_inside = true
		if event is InputEventMouseMotion:
			document.pointer_input(point, MOVE, -1, 0)
		elif WHEELS.has(event.button_index):
			if event.pressed:
				document.mouse_wheel(point, WHEELS[event.button_index] * event.factor)
		elif BUTTONS.has(event.button_index):
			var button: int = BUTTONS[event.button_index]
			var edge := CANCEL if event.canceled else (DOWN if event.pressed else UP)
			if edge == DOWN:
				if not _mouse_buttons.has(button):
					_mouse_buttons.append(button)
			elif _mouse_buttons.has(button):
				_mouse_buttons.erase(button)
			else:
				return false
			document.pointer_input(point, edge, -1, button)
		else:
			return false
		return true
	var id: int = event.index
	var kind := MOVE
	if event is InputEventScreenTouch:
		kind = CANCEL if event.canceled else (DOWN if event.pressed else UP)
	if kind == DOWN:
		if not document.is_ui_at(point):
			return false
		_cancel_mouse(document)
	elif not _touches.has(id):
		return false
	if kind in [DOWN, MOVE]:
		_touches[id] = point
	else:
		_touches.erase(id)
	document.pointer_input(point, kind, id, 0)
	return true
