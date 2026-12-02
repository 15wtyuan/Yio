extends Control

signal activated(element_id: String)
signal load_failed(resource_path: String, reason: String)

@export_file("*.json") var page_path := "res://yio/main.json"

const EXTENSION := "res://addons/yio/yio.gdextension"
const Assets := preload("res://addons/yio/assets.gd")
const RuntimeCanvas := preload("res://addons/yio/runtime_canvas.gd")
const Nodes := preload("res://addons/yio/nodes.gd")
const TextInput := preload("res://addons/yio/text_input.gd")
const PointerInput := preload("res://addons/yio/pointer_input.gd")
const EDIT_KEYS := {KEY_UP: 273, KEY_DOWN: 274, KEY_LEFT: 276, KEY_RIGHT: 275,
	KEY_HOME: 278, KEY_END: 279, KEY_BACKSPACE: 8, KEY_DELETE: 127, KEY_ENTER: 13,
	KEY_KP_ENTER: 13, KEY_TAB: 9, KEY_ESCAPE: 27, KEY_SPACE: 32}
var _text_input := TextInput.new()
var _pointer := PointerInput.new()
var _accepted_keys: Dictionary = {}
var _api: Nodes
var assets := Assets.new()
var _canvas: RuntimeCanvas
var _document: RefCounted
var _elements: Array[Dictionary] = []
var _boxes := PackedVector4Array()
var _dirty := false
var _pressed_id := ""

func _ready() -> void:
	if not resized.is_connected(_invalidate):
		resized.connect(_invalidate)
	if not focus_exited.is_connected(_on_focus_exited):
		focus_exited.connect(_on_focus_exited)
	if not mouse_exited.is_connected(_on_mouse_exited):
		mouse_exited.connect(_on_mouse_exited)
	set_process(false)
	if _document:
		set_process(_canvas != null)
		_invalidate()
		_sync_layout()
	elif not page_path.is_empty():
		load_page(page_path)

func load_page(path: String) -> bool:
	var file := FileAccess.open(path, FileAccess.READ)
	if file == null:
		return _fail(path, error_string(FileAccess.get_open_error()))
	var content := file.get_as_text()
	var descriptor = JSON.parse_string(content)
	if descriptor is Dictionary and descriptor.get("format") == 3 and descriptor.has("previous") and not FileAccess.file_exists(Assets.ACTIVE):
		descriptor = descriptor.previous
		content = JSON.stringify(descriptor)
	var binary: bool = descriptor is Dictionary and (descriptor.get("format") == 3 or descriptor.has("binary"))
	var type := &"YioRuntime" if binary else &"YioDocument"
	if not ClassDB.class_exists(type):
		# A fresh game can launch directly, before the editor has scanned extensions.
		GDExtensionManager.load_extension(EXTENSION)
	if not ClassDB.class_exists(type):
		return _fail(path, "missing %s in %s; close the game and run yio upgrade" % [type, EXTENSION])
	var document: RefCounted = ClassDB.instantiate(type)
	var metadata := "res://addons/yio/package.json"
	if FileAccess.file_exists(metadata):
		var installed = JSON.parse_string(FileAccess.get_file_as_string(metadata))
		if not installed is Dictionary or not document.has_method("runtime_version") or installed.get("version") != document.runtime_version():
			return _fail(metadata, "Yio runtime version mismatch; close the game and run yio upgrade")
	if binary:
		if not _load_binary(document, path, descriptor):
			return false
	else:
		var reason: String = document.open_package(content)
		if not reason.is_empty():
			return _fail(path, reason)
		_canvas = null
		assets = Assets.new()
	_release_input()
	_pointer.reset()
	_document = document
	focus_mode = Control.FOCUS_ALL if binary else Control.FOCUS_NONE
	var previous := _api
	_api = Nodes.new(document, assets, self) if binary else null
	set_process(_canvas != null)
	page_path = path
	_pressed_id = ""
	_invalidate()
	if _canvas != null and is_inside_tree():
		_advance(0.0)
	if previous:
		previous.close()
	return true

func page_root() -> Nodes.Element:
	return _api.wrap_node(_document.page_handle()) if _api else null

func close_page() -> void:
	_release_input()
	_pointer.reset()
	var previous := _api
	_api = null
	_document = null
	_canvas = null
	focus_mode = Control.FOCUS_NONE
	_elements.clear()
	_boxes.clear()
	assets = Assets.new()
	_pressed_id = ""
	set_process(false)
	queue_redraw()
	if previous:
		previous.close()

func _exit_tree() -> void:
	close_page()
	request_ready()

func _load_binary(runtime: RefCounted, path: String, descriptor: Dictionary) -> bool:
	# Keep the displayed page and its textures together if the new generation fails to open.
	var library := Assets.new()
	var bundled: bool = descriptor.get("format") == 3
	if bundled or FileAccess.file_exists(Assets.ACTIVE):
		var error := library.open()
		if not error.is_empty():
			return _fail(path, error)
	var package = descriptor.get("package", "main")
	var template = descriptor.get("template")
	if not package is String or not template is String or template.is_empty():
		return _fail(path, "invalid package or template in page descriptor")
	var location: String
	var viewport_root := descriptor.has("elements")
	if bundled:
		if not template in library.manifest.get("pages", {}).get(package, []):
			return _fail(path, "template missing from active generation")
		location = library.root.path_join("ui").path_join(package + ".pkg.bin")
		viewport_root = library.fits_viewport(package, template)
	else:
		if not descriptor.binary is String or descriptor.binary != descriptor.binary.get_file():
			return _fail(path, "expected a sibling .pkg.bin in page descriptor")
		location = path.get_base_dir().path_join(descriptor.binary)
	var file := FileAccess.open(location, FileAccess.READ)
	if file == null:
		return _fail(location, error_string(FileAccess.get_open_error()))
	var reason := library.configure_runtime(runtime, get_theme_default_font())
	if reason.is_empty():
		reason = runtime.open_package(package, template, file.get_buffer(file.get_length()), viewport_root)
	if not reason.is_empty():
		return _fail(location, reason)
	if DisplayServer.has_feature(DisplayServer.FEATURE_CLIPBOARD):
		runtime.set_clipboard(DisplayServer)
	library.prepare_subtree(runtime, runtime.page_handle())
	assets = library
	_canvas = RuntimeCanvas.new()
	return true

func _process(delta: float) -> void:
	_advance(delta)

func _advance(delta: float) -> void:
	var document := _document
	_dirty = false
	var layout := _pointer.layout(self, document, assets.manifest)
	var frame: Dictionary = document.advance(layout, delta)
	_canvas.apply(get_canvas_item(), assets, frame, _pointer.transform)
	_text_input.sync(self, document, _pointer.transform)
	var api := _api
	api.retire_removed()
	for bind: Dictionary in frame.binds:
		if api != _api or is_queued_for_deletion():
			return
		api.bind_row(bind)
	for event: Dictionary in frame.events:
		if api != _api or is_queued_for_deletion():
			return
		api.dispatch(event)
		if api != _api or is_queued_for_deletion():
			return
		if event.signal == "clicked" and not event.button.is_empty() and document.node_type(event.target) != "" and api.bindings_match(event):
			activated.emit(event.button)

func _fail(path: String, reason: String) -> bool:
	push_error("Yio: %s: %s" % [path, reason])
	load_failed.emit(path, reason)
	return false

func set_text(element_id: String, value: String) -> bool:
	if _document == null or not _document.set_text(element_id, value):
		return false
	if _canvas != null:
		assets.prepare_text(_document, value)
	_invalidate()
	return true

func set_class(element_id: String, class_name_to_set: String, enabled: bool) -> bool:
	if _document == null or not _document.set_class(element_id, class_name_to_set, enabled):
		return false
	_invalidate()
	return true

func element(element_id: String) -> Dictionary:
	_sync_layout()
	if _canvas != null:
		return _document.element(element_id)
	for i in _elements.size():
		if _elements[i].id == element_id and not element_id.is_empty():
			var result := _elements[i].duplicate()
			result.rect = _rect(i)
			return result
	return {}

func _invalidate() -> void:
	_dirty = true
	queue_redraw()

func _sync_layout() -> void:
	if not _dirty or _document == null:
		return
	if _canvas != null:
		_advance(0.0)
		return
	_elements = _document.elements()
	var font := get_theme_default_font()
	var measured := PackedVector2Array()
	for item in _elements:
		var extent := Vector2.ZERO
		if item.tag != "div":
			extent.x = font.get_string_size(item.text, HORIZONTAL_ALIGNMENT_LEFT, -1, item.font_size).x
			extent.y = item.font_size
		measured.append(extent)
	_boxes = _document.boxes(size, measured)
	_dirty = false

func _rect(i: int) -> Rect2:
	var box := _boxes[i]
	return Rect2(box.x, box.y, box.z, box.w)

func _draw() -> void:
	if _canvas != null:
		return
	_sync_layout()
	var font := get_theme_default_font()
	for i in _boxes.size():
		var rect := _rect(i)
		var item := _elements[i]
		if item.background.a > 0.0:
			draw_rect(rect, item.background)
		if item.text.is_empty():
			continue
		var px: int = item.font_size
		var baseline := rect.get_center().y + (font.get_ascent(px) - font.get_descent(px)) / 2.0
		var start := Vector2(rect.position.x + item.padding, baseline)
		var alignment := HORIZONTAL_ALIGNMENT_CENTER if item.tag == "button" else HORIZONTAL_ALIGNMENT_LEFT
		draw_string(font, start, item.text, alignment, maxf(0.0, rect.size.x - 2.0 * item.padding), px, item.color)

func set_preedit(text: String, caret := 0) -> void:
	if _canvas and has_focus():
		assets.prepare_text(_document, text)
		_text_input.set_preedit(self, _document, text, caret)

func _release_input() -> void:
	_text_input.release(self)
	for key in _accepted_keys:
		_accepted_keys[key] = false
	if _document and _document.has_method("focused_handle"):
		_pointer.cancel(_document)

func _on_focus_exited() -> void:
	_release_input()
	if _canvas:
		_document.request_node_focus(-1)

func _on_mouse_exited() -> void:
	if _canvas:
		_pointer.leave_mouse(_document)

func _notification(what: int) -> void:
	if what == NOTIFICATION_OS_IME_UPDATE and has_focus():
		set_preedit(DisplayServer.ime_get_text(), DisplayServer.ime_get_selection().x)
	elif what == NOTIFICATION_WM_MOUSE_EXIT:
		_on_mouse_exited()
	elif what in [NOTIFICATION_WM_WINDOW_FOCUS_OUT, NOTIFICATION_APPLICATION_FOCUS_OUT]:
		_release_input()
		_accepted_keys.clear()
		_text_input.window_focus(self, false)
	elif what in [NOTIFICATION_WM_WINDOW_FOCUS_IN, NOTIFICATION_APPLICATION_FOCUS_IN]:
		_text_input.window_focus(self, true)

func design_to_local(point: Vector2) -> Vector2:
	return _pointer.transform * point

func local_to_design(point: Vector2) -> Vector2:
	return _pointer.transform.affine_inverse() * point

func set_safe_insets(insets: Vector4) -> bool:
	if not _pointer.set_safe_insets(insets):
		return false
	_invalidate()
	_sync_layout()
	return true

func set_adapt_mode(mode: String) -> bool:
	if not _pointer.set_adapt_mode(mode):
		return false
	_invalidate()
	_sync_layout()
	return true

func use_display_safe_area() -> void:
	_pointer.use_display_safe_area()
	_invalidate()
	_sync_layout()

func _key_code(key: Key) -> int:
	if key >= KEY_A and key <= KEY_Z:
		return key - KEY_A + 97
	if key >= KEY_0 and key <= KEY_9:
		return key - KEY_0 + 48
	if key >= KEY_F1 and key <= KEY_F12:
		return key - KEY_F1 + 282
	return EDIT_KEYS.get(key, 0)

func _input(event: InputEvent) -> void:
	if event is InputEventKey and not event.pressed and not has_focus() and _accepted_keys.erase(event.keycode):
		get_viewport().set_input_as_handled()

func _route_key(event: InputEventKey) -> void:
	var document := _document
	# A queued click and a key can arrive before the next process frame.
	_advance(0.0)
	if document != _document or is_queued_for_deletion():
		return
	var code := _key_code(event.keycode)
	if event.pressed:
		var consumed_by_ime := _text_input.consume_key(self, event)
		var focused: int = document.focused_handle()
		var text_control: bool = focused >= 0 and document.node_type(focused) in ["TextField", "TextArea", "NumberField"]
		var navigation := event.keycode in [KEY_ENTER, KEY_KP_ENTER, KEY_ESCAPE, KEY_SPACE, KEY_UP, KEY_DOWN, KEY_LEFT, KEY_RIGHT, KEY_HOME, KEY_END]
		if consumed_by_ime or document.has_modal() or text_control or event.keycode == KEY_TAB or (focused >= 0 and navigation):
			accept_event()
			_accepted_keys[event.keycode] = not consumed_by_ime
		if consumed_by_ime:
			return
	elif _accepted_keys.has(event.keycode):
		# Escape may have blurred the field or closed a modal on the preceding key-down.
		accept_event()
		var deliver: bool = _accepted_keys[event.keycode]
		_accepted_keys.erase(event.keycode)
		if not deliver:
			return
	var mods := int(event.shift_pressed) | (int(event.ctrl_pressed or event.meta_pressed) << 1) | (int(event.alt_pressed) << 2)
	var paste := event.pressed and event.keycode == KEY_V and event.is_command_or_control_pressed()
	if paste and document.focused_editor() >= 0 and DisplayServer.has_feature(DisplayServer.FEATURE_CLIPBOARD):
		assets.prepare_text(document, DisplayServer.clipboard_get())
	if event.pressed and event.unicode >= 32:
		assets.prepare_text(document, String.chr(event.unicode))
	document.key_input(code, mods, event.pressed, event.unicode)
	_advance(0.0)

func _has_point(point: Vector2) -> bool:
	if not Rect2(Vector2.ZERO, size).has_point(point) or not _document:
		return false
	return not _canvas or _document.is_ui_at(local_to_design(point))

func _gui_input(event: InputEvent) -> void:
	if _canvas != null:
		_sync_layout()
		if not _canvas:
			return
		if event is InputEventKey:
			_route_key(event)
		elif _pointer.suppresses_mouse(event):
			accept_event()
		elif _pointer.handle(_document, event):
			if event is InputEventScreenTouch or (event is InputEventMouseButton and event.button_index == MOUSE_BUTTON_LEFT):
				if event.pressed:
					grab_focus()
				else:
					_text_input.pointer_released()
			accept_event()
		return
	if event is InputEventMouseButton and event.button_index == MOUSE_BUTTON_LEFT:
		_sync_layout()
		var hit := ""
		for i in range(_boxes.size() - 1, -1, -1):
			if _rect(i).has_point(event.position):
				if _elements[i].tag == "button":
					hit = _elements[i].id
				break
		if event.pressed:
			_pressed_id = hit
		else:
			var clicked := not hit.is_empty() and hit == _pressed_id
			_pressed_id = ""
			if clicked:
				activated.emit(hit)
		accept_event()
