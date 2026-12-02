extends "res://probe.gd"

var lifecycle: Array[String] = []

func _ready() -> void:
	var session := "i02-%d-%d" % [OS.get_process_id(), Time.get_ticks_usec()]
	folder = ProjectSettings.globalize_path("user://".path_join(session))
	if DirAccess.make_dir_recursive_absolute(folder) != OK:
		push_error("Could not create replay directory")
		return
	open_stage()
	# Keep I02 scrollable even on a tablet, as in the 960 × 436 desktop specimen.
	stage.anchor_bottom = 0
	get_viewport().size_changed.connect(_size_stage)
	_size_stage()
	await get_tree().process_frame
	save_reply(snapshot())
	print("YIO_I02_SESSION ", session)

func _size_stage() -> void:
	var viewport_size := get_viewport().get_visible_rect().size
	stage.offset_bottom = minf(viewport_size.y, viewport_size.x * 436 / 960)

func _notification(what: int) -> void:
	if what == NOTIFICATION_APPLICATION_PAUSED:
		lifecycle.append("paused")
	elif what == NOTIFICATION_APPLICATION_RESUMED:
		lifecycle.append("resumed")

func snapshot() -> Dictionary:
	var state := super.snapshot()
	state.rootScroll = vec(stage.page_root().scroll_position)
	state.lifecycle = lifecycle.duplicate()
	state.keyboardHeight = DisplayServer.virtual_keyboard_get_height() if DisplayServer.has_feature(DisplayServer.FEATURE_VIRTUAL_KEYBOARD) else 0
	state.androidEditorActive = stage._text_input._android != null
	state.imeInsetsVisible = stage._text_input._keyboard_visible
	state.keyboardOffset = vec(stage._pointer.transform.origin - stage._pointer.layout_transform.origin)
	state.screenHeight = DisplayServer.screen_get_size(get_window().current_screen).y
	var to_screen: Transform2D = stage.get_viewport().get_screen_transform() * stage.get_global_transform_with_canvas()
	for id: String in ids:
		var field = stage.page_root().find(id)
		if field.focused:
			var caret: Rect2 = stage._document.editor_caret(field._handle)
			state.fields[id]["caretTop"] = vec(to_screen * stage.design_to_local(caret.position))
			state.fields[id]["caretBottom"] = vec(to_screen * stage.design_to_local(caret.end))
	var memo: Rect2 = stage.page_root().find("sample").rect
	state.secondLine = vec((to_screen * stage.design_to_local(memo.position + Vector2(220, 44))).round())
	var field: Rect2 = stage.page_root().find("limited").rect
	# Start on the scrollable page beside the editors to avoid a text selection drag.
	state.swipeStart = vec((to_screen * stage.design_to_local(Vector2(field.end.x + 300, field.end.y))).round())
	state.swipeEnd = vec((to_screen * stage.design_to_local(Vector2(field.end.x + 300, field.position.y - 100))).round())
	return state
