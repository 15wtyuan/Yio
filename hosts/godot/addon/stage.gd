extends Control

signal activated(element_id: String)
signal load_failed(resource_path: String, reason: String)

@export_file("*.json") var page_path := "res://yio/main.json"

const EXTENSION := "res://addons/yio/yio.gdextension"
var assets = preload("res://addons/yio/assets.gd").new()
var _font: Font
var _document: RefCounted
var _elements: Array[Dictionary] = []
var _boxes := PackedVector4Array()
var _dirty := false
var _pressed_id := ""

func _ready() -> void:
	resized.connect(_invalidate)
	if not page_path.is_empty():
		load_page(page_path)

func load_page(path: String) -> bool:
	if not ClassDB.class_exists(&"YioDocument"):
		# A fresh game can launch directly, before the editor has scanned extensions.
		GDExtensionManager.load_extension(EXTENSION)
	if not ClassDB.class_exists(&"YioDocument"):
		return _fail(path, "could not load " + EXTENSION)
	var file := FileAccess.open(path, FileAccess.READ)
	if file == null:
		return _fail(path, error_string(FileAccess.get_open_error()))
	var document: RefCounted = ClassDB.instantiate(&"YioDocument")
	var metadata := "res://addons/yio/package.json"
	if FileAccess.file_exists(metadata):
		var installed = JSON.parse_string(FileAccess.get_file_as_string(metadata))
		if not installed is Dictionary or not document.has_method("runtime_version") or installed.get("version") != document.runtime_version():
			return _fail(metadata, "Yio runtime version mismatch; close the game and run yio upgrade")
	var content := file.get_as_text()
	var descriptor = JSON.parse_string(content)
	if descriptor is Dictionary and descriptor.get("format") == 3 and descriptor.has("previous") and not FileAccess.file_exists(assets.ACTIVE):
		content = JSON.stringify(descriptor.previous)
	elif descriptor is Dictionary and descriptor.get("format") == 3:
		var error: String = assets.open()
		if not error.is_empty():
			return _fail(path, error)
		var package: String = descriptor.package
		var template: String = descriptor.template
		if not template in assets.manifest.get("pages", {}).get(package, []):
			return _fail(path, "template missing from active generation")
		var folder := "" if package == "main" else package
		var location: String = assets.root.path_join("pages").path_join(folder).path_join(template + ".json")
		content = FileAccess.get_file_as_string(location)
		_font = assets.font()
	else:
		_font = null
	var reason: String = document.open_package(content)
	if not reason.is_empty():
		return _fail(path, reason)
	_document = document
	page_path = path
	_pressed_id = ""
	_invalidate()
	return true

func _fail(path: String, reason: String) -> bool:
	push_error("Yio: %s: %s" % [path, reason])
	load_failed.emit(path, reason)
	return false

func set_text(element_id: String, value: String) -> bool:
	if _document == null or not _document.set_text(element_id, value):
		return false
	_invalidate()
	return true

func set_class(element_id: String, class_name_to_set: String, enabled: bool) -> bool:
	if _document == null or not _document.set_class(element_id, class_name_to_set, enabled):
		return false
	_invalidate()
	return true

func element(element_id: String) -> Dictionary:
	_sync_layout()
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
	_elements = _document.elements()
	var font := _font if _font != null else get_theme_default_font()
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
	_sync_layout()
	var font := _font if _font != null else get_theme_default_font()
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

func _gui_input(event: InputEvent) -> void:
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
