extends Node

func _ready() -> void:
	get_window().content_scale_size = Vector2i(960, 640)
	get_window().content_scale_mode = Window.CONTENT_SCALE_MODE_CANVAS_ITEMS
	run.call_deferred()

func frames() -> void:
	await get_tree().process_frame
	await get_tree().process_frame

func click(point: Vector2) -> void:
	var motion := InputEventMouseMotion.new()
	motion.position = point
	get_viewport().push_input(motion, true)
	for pressed: bool in [true, false]:
		var event := InputEventMouseButton.new()
		event.position = point
		event.button_index = MOUSE_BUTTON_LEFT
		event.button_mask = MOUSE_BUTTON_MASK_LEFT if pressed else 0
		event.pressed = pressed
		get_viewport().push_input(event, true)
		await frames()

func run() -> void:
	var game := get_tree().current_scene
	var observations := []
	for index in 2:
		if index:
			game.Open()
		await frames()
		var point: Vector2 = game.Point()
		var stack = get_viewport().get_meta(&"_yio_stage_stack")
		var stage: Control = stack.owner
		var root = stage.page_root()
		var button = root.find("collect")
		var runtime: WeakRef = weakref(stage._document)
		var canvas: WeakRef = weakref(stage._canvas)
		var calls := {"activated": 0, "root_released": 0, "button_released": 0}
		var activated := func(id): calls.activated += int(id == "collect")
		stage.activated.connect(activated)
		root.released.connect(func(): calls.root_released += 1)
		button.released.connect(func(): calls.button_released += 1)
		var path := {"stages": stack.stages.size(), "stage": stage.get_script().resource_path,
			"runtime": stage._document.get_class(), "canvas": stage._canvas.get_script().resource_path,
			"page": stage.page_path, "subscribers": button.get_signal_connection_list(&"clicked").size()}
		var initial := [game.Label(), game.Selected()]
		await click(point)
		var clicked := [game.Label(), game.Selected(), game.Clicks()]
		var before: Dictionary = stage.resource_counts()
		game.Close()
		await click(point)
		stage.activated.disconnect(activated)
		observations.append({"initial": initial, "clicked": clicked, "after_close": game.Clicks(),
			"released": game.Released(), "retired_clicks": game.RetiredClicks(), "path": path,
			"calls": calls, "before": before, "after": stage.resource_counts(),
			"runtime_freed": runtime.get_ref() == null, "canvas_freed": canvas.get_ref() == null,
			"remaining_click_subscribers": button.get_signal_connection_list(&"clicked").size()})
	print("YIO_PAGE_LIFETIME ", JSON.stringify(observations))
	get_tree().quit()
