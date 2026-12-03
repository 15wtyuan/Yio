extends Node

var stage: Control
var directory: String
var specimen: String
var pressed := false

func frames(count := 2) -> void:
	for i in count:
		await get_tree().process_frame

func button(point: Vector2, index: MouseButton, down: bool) -> void:
	var event := InputEventMouseButton.new()
	event.position = stage.design_to_viewport(point)
	event.button_index = index
	event.pressed = down
	if index == MOUSE_BUTTON_LEFT:
		pressed = down
	event.button_mask = MOUSE_BUTTON_MASK_LEFT if pressed else 0
	get_viewport().push_input(event, true)

func motion(point: Vector2) -> void:
	var event := InputEventMouseMotion.new()
	event.position = stage.design_to_viewport(point)
	event.button_mask = MOUSE_BUTTON_MASK_LEFT if pressed else 0
	get_viewport().push_input(event, true)

func rect(id: String) -> Rect2:
	var element: Dictionary = stage.element(id)
	assert(element.has("rect"), "Missing element " + id)
	return element.rect

func viewport_rect(design: Rect2) -> Rect2:
	var origin: Vector2 = stage.design_to_viewport(design.position)
	return Rect2(origin, stage.design_to_viewport(design.end) - origin)

func reveal(id: String) -> void:
	var visible := viewport_rect(stage.page_root().rect).intersection(get_viewport().get_visible_rect()).grow(-5)
	var last := INF
	for i in 150:
		var y: float = stage.design_to_viewport(rect(id).get_center()).y
		if (y >= visible.position.y and y < visible.end.y) or y == last:
			return
		last = y
		wheel(stage.viewport_to_design(visible.get_center()), 1 if y >= visible.end.y else -1)
		await frames()

func wheel(point: Vector2, turns: int) -> void:
	var index := MOUSE_BUTTON_WHEEL_DOWN if turns > 0 else MOUSE_BUTTON_WHEEL_UP
	motion(point)
	for i in absi(turns):
		button(point, index, true)
		button(point, index, false)

func click(id: String) -> void:
	await reveal(id)
	var point := rect(id).get_center()
	motion(point)
	button(point, MOUSE_BUTTON_LEFT, true)
	button(point, MOUSE_BUTTON_LEFT, false)
	await frames()

func act(step: Dictionary) -> void:
	if step.has("reveal"):
		await reveal(step.reveal)
	if step.has("mouse"):
		var m: Array = step.mouse
		var point := rect(m[1]).position + Vector2(m[2], m[3])
		motion(point)
		if m[0] != "move":
			button(point, MOUSE_BUTTON_LEFT, m[0] == "down")
	if step.has("wheel"):
		wheel(rect(step.wheel[0]).get_center(), int(step.wheel[1]))
	if step.has("click"):
		await click(step.click)
	if step.has("tap"):
		var t: Array = step.tap
		var point := rect(t[0]).position + Vector2(t[1], t[2])
		motion(point)
		button(point, MOUSE_BUTTON_LEFT, true)
		button(point, MOUSE_BUTTON_LEFT, false)
	await frames(ceili(step.get("wait_ms", 0) * 0.06) + 2)

func box(r: Rect2) -> Array:
	return [r.position.x, r.position.y, r.size.x, r.size.y]

func read_probe(check: Dictionary, frame: Image) -> Dictionary:
	var r := rect(check.id)
	var result := {}
	if check.has("focus"):
		result.focus = check.id if stage.page_root().find(check.id).focused else ""
	if check.has("size"):
		result.size = [r.size.x, r.size.y]
	if check.has("relative"):
		var delta := r.position - rect(check.relative).position
		result.pos = [delta.x, delta.y]
	if check.has("ink") or check.has("ellipsis"):
		var pixels := viewport_rect(r)
		var next_pixel: Vector2 = stage.design_to_viewport(r.position + Vector2.RIGHT)
		result.rasterScale = pixels.position.distance_to(next_pixel)
		if check.has("ink"):
			result.inkRect = [pixels.position.x, pixels.position.y, pixels.end.x, pixels.end.y]
		if check.has("ellipsis"):
			result.glyphBoxes = [box(pixels), box(viewport_rect(rect("ellipsis-reference")))]
	if check.has("at"):
		var pt := r.position + Vector2(check.at[0], check.at[1])
		result.color = frame.get_pixelv(Vector2i(stage.design_to_viewport(pt))).to_html(false)
	if check.has("text"):
		result.text = stage.element(check.id).text
	return result

func _ready() -> void:
	run.call_deferred()

func run() -> void:
	stage = get_tree().current_scene.get_node("Stage")
	var args := OS.get_cmdline_user_args()
	directory = args[0]
	specimen = args[1]
	await frames()
	var catalog = stage.page_root()
	await click("open-" + specimen)
	if stage.page_path != "res://yio/museum/%s.json" % specimen or catalog.is_live():
		push_error("Catalog did not open " + specimen)
		get_tree().quit(2)
		return
	var steps: Array = JSON.parse_string(FileAccess.get_file_as_string("res://steps.json"))
	var states := []
	for step: Dictionary in steps:
		await act(step)
		await RenderingServer.frame_post_draw
		var frame := get_viewport().get_texture().get_image()
		var readings := []
		for check: Dictionary in step.checks:
			readings.append(read_probe(check, frame))
		if frame.save_png(directory.path_join("%s-%s.png" % [specimen, states.size()])) != OK:
			get_tree().quit(3)
			return
		states.append(readings)
	var specimen_root = stage.page_root()
	await click("open-home")
	if stage.page_path != "res://yio/museum/home.json" or specimen_root.is_live():
		push_error("Return failed " + specimen)
		get_tree().quit(2)
		return
	print("YIO_VISUAL ", JSON.stringify(states))
	get_tree().quit()
