extends RefCounted

var _document: RefCounted
var _editing := -1
var _ime_active := false
var _window_focused := true
var _anchor: Variant
var _android_keyboard := false

func sync(stage: Control, document: RefCounted, layout := Transform2D.IDENTITY) -> void:
	var window := stage.get_window() if stage.is_inside_tree() else null
	var next: int = document.focused_editor() if window and stage.has_focus() and _window_focused else -1
	if document != _document or next != _editing:
		release(stage)
		_document = document
		_editing = next
		if _editing >= 0 and DisplayServer.has_feature(DisplayServer.FEATURE_IME):
			_ime_active = true
	if _ime_active:
		var caret: Rect2 = document.editor_caret(_editing)
		var to_client := stage.get_viewport().get_screen_transform() * stage.get_global_transform_with_canvas()
		var point := to_client * layout * Vector2(caret.position.x, caret.end.y)
		var anchor := Vector2i(point.round())
		if anchor != _anchor:
			# X11's XIM child can lose native focus while the field stays focused.
			# Like Godot's LineEdit, recheck it when positioning the caret on X11.
			if _anchor == null or DisplayServer.get_name() == "X11":
				DisplayServer.window_set_ime_active(true, window.get_window_id())
			DisplayServer.window_set_ime_position(anchor, window.get_window_id())
			_anchor = anchor

func pointer_released() -> void:
	_anchor = null

func touch_editor(stage: Control, layout: Transform2D, event: Dictionary) -> void:
	if _editing < 0 or event.contact < 0 or not event.route.has(_editing) or DisplayServer.get_name() != "Android":
		return
	var text: String = _document.editor_value(_editing)
	var selection: Vector2i = _document.editor_selection(_editing)
	# Yio stores UTF-8 byte offsets. GodotEditText.setSelection takes Java UTF-16 units.
	var bytes := text.to_utf8_buffer()
	var start := bytes.slice(0, mini(selection.x, selection.y)).get_string_from_utf8().to_utf16_buffer().size() >> 1
	var end := bytes.slice(0, maxi(selection.x, selection.y)).get_string_from_utf8().to_utf16_buffer().size() >> 1
	var type := DisplayServer.KEYBOARD_TYPE_DEFAULT
	match _document.node_type(_editing):
		"TextArea": type = DisplayServer.KEYBOARD_TYPE_MULTILINE
		"NumberField": type = DisplayServer.KEYBOARD_TYPE_NUMBER_DECIMAL
	var to_client := stage.get_viewport().get_screen_transform() * stage.get_global_transform_with_canvas()
	var field: Rect2 = _document.node_rect(_editing)
	DisplayServer.virtual_keyboard_show(text, to_client * layout * field, type, -1, start, end if start != end else -1)
	_android_keyboard = true

func keyboard_offset(stage: Control, layout: Transform2D) -> Vector2:
	if not _android_keyboard:
		return Vector2.ZERO
	var height := DisplayServer.virtual_keyboard_get_height()
	if height <= 0:
		return Vector2.ZERO
	var window := stage.get_window()
	var screen := window.current_screen
	var keyboard_top := DisplayServer.screen_get_position(screen).y + DisplayServer.screen_get_size(screen).y - window.position.y - height
	var to_client := stage.get_viewport().get_screen_transform() * stage.get_global_transform_with_canvas()
	var caret: Rect2 = _document.editor_caret(_editing)
	var bottom := (to_client * layout * caret.grow(4.0)).end.y
	# Both hit testing and drawing must use this same translation while the IME covers the page.
	var delta := Vector2(0.0, minf(0.0, keyboard_top - bottom))
	return to_client.affine_inverse().basis_xform(delta)

func set_preedit(stage: Control, document: RefCounted, text: String, caret: int) -> void:
	if document == _document and _editing >= 0 and stage.has_focus() and _window_focused:
		document.write_composition(_editing, text, caret)

func consume_key(stage: Control, event: InputEventKey) -> bool:
	if not event.pressed:
		return false
	if not stage.has_focus() or _editing < 0 or _document.editor_composition(_editing).is_empty():
		return false
	# A committed string arrives as Unicode key events. The IME owns navigation and confirmation.
	if event.keycode == KEY_ESCAPE:
		_document.write_composition(_editing, "", 0)
	elif event.unicode >= 32 and event.keycode in [KEY_NONE, KEY_UNKNOWN]:
		_document.write_composition(_editing, "", 0)
		return false
	return true

func window_focus(stage: Control, focused: bool) -> void:
	_window_focused = focused
	if not focused:
		release(stage)

func release(stage: Control) -> void:
	if _android_keyboard:
		DisplayServer.virtual_keyboard_hide()
		_android_keyboard = false
	if _editing >= 0:
		_document.write_composition(_editing, "", 0)
	var deactivate := _ime_active
	_ime_active = false
	_editing = -1
	_document = null
	_anchor = null
	if deactivate and stage.is_inside_tree() and stage.get_window():
		DisplayServer.window_set_ime_active(false, stage.get_window().get_window_id())
