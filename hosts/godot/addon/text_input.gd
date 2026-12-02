extends RefCounted

var _document: RefCounted
var _editing := -1
var _ime_active := false
var _window_focused := true
var _anchor: Variant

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
			if _anchor == null or (DisplayServer.get_name() == "X11" and OS.get_environment("YIO_XIM_ACTIVATION") != "focus-only"):
				print("XIMTRACE activate ",Time.get_ticks_msec()," ",anchor)
				DisplayServer.window_set_ime_active(true, window.get_window_id())
			DisplayServer.window_set_ime_position(anchor, window.get_window_id())
			_anchor = anchor

func pointer_released() -> void:
	_anchor = null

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
	if _editing >= 0:
		_document.write_composition(_editing, "", 0)
	var deactivate := _ime_active
	_ime_active = false
	_editing = -1
	_document = null
	_anchor = null
	if deactivate and stage.is_inside_tree() and stage.get_window():
		DisplayServer.window_set_ime_active(false, stage.get_window().get_window_id())
