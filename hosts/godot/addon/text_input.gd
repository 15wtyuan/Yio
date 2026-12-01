extends RefCounted

var _document: RefCounted
var _editing := -1
var _ime_active := false
var _window_focused := true
var _anchor: Variant
var _consumed_keys: Dictionary = {}

func sync(stage: Control, document: RefCounted, layout := Transform2D.IDENTITY) -> void:
	var next: int = document.focused_editor() if stage.has_focus() and _window_focused else -1
	if document != _document or next != _editing:
		release(stage)
		_document = document
		_editing = next
		if _editing >= 0 and DisplayServer.has_feature(DisplayServer.FEATURE_IME):
			_ime_active = true
	if _ime_active:
		var caret: Rect2 = document.editor_caret(_editing)
		var point := stage.get_screen_transform() * layout * Vector2(caret.position.x, caret.end.y)
		var anchor := Vector2i(point.round())
		if anchor != _anchor:
			# X11 can return focus to the game window after a click. Reclaim its XIM child
			# when placing the caret, as Godot's LineEdit does.
			DisplayServer.window_set_ime_active(true, stage.get_window().get_window_id())
			DisplayServer.window_set_ime_position(anchor, stage.get_window().get_window_id())
			_anchor = anchor

func pointer_released() -> void:
	_anchor = null

func set_preedit(stage: Control, document: RefCounted, text: String, caret: int) -> void:
	if document == _document and _editing >= 0 and stage.has_focus() and _window_focused:
		document.write_composition(_editing, text, caret)

func consume_key(stage: Control, event: InputEventKey) -> bool:
	if not event.pressed:
		return _consumed_keys.erase(event.keycode)
	if not stage.has_focus() or _editing < 0 or _document.editor_composition(_editing).is_empty():
		return false
	# A committed string arrives as Unicode key events. The IME owns navigation and confirmation.
	if event.keycode == KEY_ESCAPE:
		_document.write_composition(_editing, "", 0)
	elif event.unicode >= 32 and event.keycode not in [KEY_ENTER, KEY_KP_ENTER]:
		_document.write_composition(_editing, "", 0)
		return false
	_consumed_keys[event.keycode] = true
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
	_consumed_keys.clear()
	if deactivate:
		DisplayServer.window_set_ime_active(false, stage.get_window().get_window_id())
