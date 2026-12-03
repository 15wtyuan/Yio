extends Node

func _ready() -> void:
	run.call_deferred()

func click(stage: Control, id: String) -> void:
	var element: Dictionary = stage.element(id)
	if element.is_empty():
		push_error("P04 missing button " + id)
		get_tree().quit(2)
		return
	var position: Vector2 = element.rect.get_center()
	var motion := InputEventMouseMotion.new()
	motion.position = position
	get_viewport().push_input(motion, true)
	for pressed: bool in [true, false]:
		var event := InputEventMouseButton.new()
		event.position = position
		event.button_index = MOUSE_BUTTON_LEFT
		event.button_mask = MOUSE_BUTTON_MASK_LEFT if pressed else 0
		event.pressed = pressed
		get_viewport().push_input(event, true)
	await get_tree().process_frame
	await get_tree().process_frame

func run() -> void:
	var stages: Array = get_viewport().get_meta(&"_yio_stage_stack").stages
	if stages.size() != 1:
		push_error("P04 expected exactly one registered page stage")
		get_tree().quit(2)
		return
	var stage: Control = stages[0]
	var directory := OS.get_cmdline_user_args()[-1]
	var states := {}
	var runtimes := {}
	var subscribers := []
	for state: String in ["initial", "wide", "tall", "filled", "empty", "reset"]:
		if state == "reset":
			await click(stage, "reset")
		elif state != "initial":
			await click(stage, "toggle-" + ("filled" if state == "empty" else state))
		await click(stage, "count")
		runtimes[stage._document.get_instance_id()] = true
		var count_button = stage.page_root().find("count")
		subscribers.append(count_button.get_signal_connection_list(&"clicked").size())
		await RenderingServer.frame_post_draw
		var frame := get_viewport().get_texture().get_image()
		var box: Rect2 = stage.element("sample").rect
		var button: Rect2 = stage.element("count").rect
		var offset := button.position - box.position
		var w := box.size.x
		var h := box.size.y
		var colors := []
		for point: Vector2 in [Vector2(2,2), Vector2(w-2,2), Vector2(2,h-2), Vector2(w-2,h-2), Vector2(10,24)]:
			colors.append(frame.get_pixelv(Vector2i(box.position + point)).to_html(false))
		states[state] = {"size": [w, h], "colors": colors, "count": stage.element("readout").text,
			"button": [offset.x, offset.y, button.size.x, button.size.y]}
		if frame.save_png(directory.path_join("P04-%s.png" % state)) != OK:
			get_tree().quit(3)
			return
	print("YIO_P04 ", JSON.stringify(states))
	print("YIO_P04_HOST ", JSON.stringify({"stages": stages.size(), "runtimes": runtimes.size(),
		"page": stage.page_path, "stage": stage.get_script().resource_path,
		"runtime": stage._document.get_class(), "canvas": stage._canvas.get_script().resource_path,
		"count_subscribers": subscribers}))
	get_tree().quit()
