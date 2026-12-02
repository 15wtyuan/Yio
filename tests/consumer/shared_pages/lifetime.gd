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
		var initial := [game.Label(), game.Selected()]
		await click(point)
		var clicked := [game.Label(), game.Selected(), game.Clicks()]
		game.Close()
		await click(point)
		observations.append({"initial": initial, "clicked": clicked, "after_close": game.Clicks(),
			"released": game.Released(), "retired_clicks": game.RetiredClicks()})
	print("YIO_PAGE_LIFETIME ", JSON.stringify(observations))
	get_tree().quit()
