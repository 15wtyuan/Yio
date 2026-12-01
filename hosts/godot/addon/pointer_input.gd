extends RefCounted

enum { DOWN, UP, MOVE, CANCEL }
const MODES := {"letterbox": 0, "fit-width": 1, "fit-height": 2}
const BUTTONS := {MOUSE_BUTTON_LEFT: 0, MOUSE_BUTTON_MIDDLE: 1, MOUSE_BUTTON_RIGHT: 2}
const WHEELS := {
	MOUSE_BUTTON_WHEEL_UP: Vector2.DOWN, MOUSE_BUTTON_WHEEL_DOWN: Vector2.UP,
	MOUSE_BUTTON_WHEEL_LEFT: Vector2.RIGHT, MOUSE_BUTTON_WHEEL_RIGHT: Vector2.LEFT,
}

var transform := Transform2D.IDENTITY
var _contacts: Dictionary[int, Vector2] = {}
var _mode := ""
var _insets := Vector4.ZERO
var _custom_insets := false
var _size := Vector2.ZERO
var _safe := Rect2()
var _root_size := Vector2.ONE

func reset() -> void:
	_contacts.clear()
	_size = Vector2.ZERO
	transform = Transform2D.IDENTITY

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
	elif OS.has_feature("mobile"):
		# Display safe area is in screen pixels. The stage may be embedded in a transformed Control.
		safe = full.intersection(stage.get_screen_transform().affine_inverse() * Rect2(DisplayServer.get_display_safe_area()))
	return safe if safe.has_area() else full

func layout(stage: Control, document: RefCounted, manifest: Dictionary) -> Vector2:
	var size := stage.size
	if size.x <= 0.0 or size.y <= 0.0:
		return _root_size
	var safe := _safe_area(stage)
	if size != _size or safe != _safe:
		var design: Dictionary = manifest.get("design", {})
		var design_size := Vector2(design.get("w", size.x), design.get("h", size.y))
		var mode: String = manifest.get("match_mode", "letterbox") if _mode.is_empty() else _mode
		var mapping: Dictionary = document.configure_viewport(design_size, size, safe, MODES[mode])
		transform = mapping.transform
		_root_size = mapping.root_size
		_size = size
		_safe = safe
	return _root_size

func cancel(document: RefCounted) -> void:
	if document:
		for id: int in _contacts:
			document.pointer_input(_contacts[id], CANCEL, id, 0)
	_contacts.clear()

func handle(document: RefCounted, event: InputEvent) -> bool:
	if event.device == InputEvent.DEVICE_ID_EMULATION:
		return false
	if not (event is InputEventMouse or event is InputEventScreenTouch or event is InputEventScreenDrag):
		return false
	var point: Vector2 = transform.affine_inverse() * event.position
	if event is InputEventMouseButton and WHEELS.has(event.button_index):
		if event.pressed:
			document.mouse_wheel(point, WHEELS[event.button_index] * event.factor)
		return true
	var id := -1
	var button := 0
	var kind := MOVE
	if event is InputEventMouseButton:
		if not BUTTONS.has(event.button_index):
			return false
		button = BUTTONS[event.button_index]
		kind = CANCEL if event.canceled else (DOWN if event.pressed else UP)
	elif event is InputEventScreenTouch:
		id = event.index
		kind = CANCEL if event.canceled else (DOWN if event.pressed else UP)
	elif event is InputEventScreenDrag:
		id = event.index
	if kind == DOWN:
		_contacts[id] = point
	elif _contacts.has(id):
		if kind == MOVE:
			_contacts[id] = point
		else:
			_contacts.erase(id)
	elif id >= 0 or kind != MOVE:
		# A release may arrive after a focus loss or after changing pages.
		return false
	document.pointer_input(point, kind, id, button)
	return true
