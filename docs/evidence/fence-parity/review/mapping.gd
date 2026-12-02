extends Node

func _ready() -> void:
	run.call_deferred()

func run() -> void:
	var stage = get_tree().current_scene
	for i in 4:
		await get_tree().process_frame
	var pos: Vector2 = stage.design_to_local(Vector2(100, 50))
	var design: Vector2 = stage.local_to_design(Vector2(200, 100))
	await RenderingServer.frame_post_draw
	var frame := get_viewport().get_texture().get_image()
	var hits: Array[String] = []
	stage.activated.connect(func(id: String): hits.append(id))
	var mouse := InputEventMouseMotion.new()
	mouse.position = Vector2(200, 100)
	get_viewport().push_input(mouse, true)
	for down in [true, false]:
		var click := InputEventMouseButton.new()
		click.position = mouse.position
		click.button_index = MOUSE_BUTTON_LEFT
		click.button_mask = MOUSE_BUTTON_MASK_LEFT if down else 0
		click.pressed = down
		get_viewport().push_input(click, true)
		await get_tree().process_frame
	await get_tree().process_frame
	var result := {"display": [pos.x, pos.y], "design": [design.x, design.y], "hit": hits,
		"viewport": [frame.get_width(), frame.get_height()],
		"pixel": frame.get_pixel(200, 100).to_html(false),
		"background": frame.get_pixel(100, 50).to_html(false)}
	print("YIO_MAPPING " + JSON.stringify(result))
	get_tree().quit()
