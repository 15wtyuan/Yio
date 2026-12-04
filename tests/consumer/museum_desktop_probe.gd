extends Node

const UI := preload("res://addons/yio/nodes.gd")
var game
var stage
var output_dir: String

func _ready() -> void:
	var args := OS.get_cmdline_user_args()
	if args.is_empty():
		return
	output_dir = args[0]
	run_audit.call_deferred()

func frames(count := 4) -> void:
	for _i in count:
		await get_tree().process_frame

func design_point(id: String, offset: Vector2) -> Vector2:
	var box: Rect2 = stage.element(id).rect
	return stage.design_to_local(box.position + offset)

func click(id: String, offset := Vector2(-1, -1)) -> void:
	var box: Rect2 = stage.element(id).rect
	var pos: Vector2 = stage.design_to_local(box.get_center() if offset.x < 0 else box.position + offset)
	var motion := InputEventMouseMotion.new()
	motion.position = pos
	get_viewport().push_input(motion, true)
	await frames(2)
	for pressed in [true, false]:
		var event := InputEventMouseButton.new()
		event.position = pos
		event.button_index = MOUSE_BUTTON_LEFT
		event.button_mask = MOUSE_BUTTON_MASK_LEFT if pressed else 0
		event.pressed = pressed
		get_viewport().push_input(event, true)
		await frames(2)

func capture_image() -> Image:
	await RenderingServer.frame_post_draw
	return get_viewport().get_texture().get_image()

func pixel_hex(frame: Image, id: String, offset: Vector2) -> String:
	var p := design_point(id, offset)
	return frame.get_pixel(int(p.x), int(p.y)).to_html(false)

func audit_p04() -> Dictionary:
	game.open("P04")
	await frames(8)
	var states := {}
	for state: String in ["initial", "wide", "tall", "filled", "empty", "reset"]:
		if state == "reset":
			await click("reset")
			await frames(6)
		elif state != "initial":
			await click("toggle-" + ("filled" if state == "empty" else state))
			await frames(4)
		await click("count")
		await frames(4)
		var frame := await capture_image()
		frame.save_png(output_dir.path_join("P04-" + state + ".png"))
		var box: Rect2 = stage.element("sample").rect
		var btn: Rect2 = stage.element("count").rect
		var w := box.size.x
		var h := box.size.y
		var colors := []
		for pt in [Vector2(2, 2), Vector2(w - 2, 2), Vector2(2, h - 2), Vector2(w - 2, h - 2), Vector2(10, 24)]:
			colors.append(pixel_hex(frame, "sample", pt))
		states[state] = {
			"size": [w, h],
			"colors": colors,
			"button": [btn.position.x - box.position.x, btn.position.y - box.position.y, btn.size.x, btn.size.y],
			"count": stage.page_root().find("readout").text,
		}
	return states

func audit_h03() -> Dictionary:
	game.open("H03")
	await frames(18)
	var states := {}
	for state: String in ["initial", "tinted", "released", "rebound"]:
		if state == "initial":
			await click("mask-a", Vector2(1, 1))
			var initial_hits: String = stage.page_root().find("shader-hits").text.replace(" ", "")
			if initial_hits != "A0/B0":
				push_error("Rounded corner received a click: " + initial_hits)
				get_tree().quit(1)
				return {}
			await click("mask-a", Vector2(60, 40))
			await click("mask-b", Vector2(60, 40))
		else:
			await click("shader-release" if state == "released" else "shader-tint")
		await frames(6)
		var frame := await capture_image()
		frame.save_png(output_dir.path_join("H03-" + state + ".png"))
		var sample_card := func(id: String) -> Array:
			return [
				pixel_hex(frame, id, Vector2(60, 40)),
				pixel_hex(frame, id, Vector2(24, 20)),
				pixel_hex(frame, id, Vector2(1, 1)),
			]
		states[state] = {
			"a": sample_card.call("mask-a"),
			"b": sample_card.call("mask-b"),
			"hits": stage.page_root().find("shader-hits").text.replace(" ", ""),
			"bindings": stage.resource_counts().shader_bindings,
		}
	var source := Image.create_empty(4, 4, false, Image.FORMAT_RGBA8)
	source.fill(Color("#ba65d3"))
	var texture := ImageTexture.create_from_image(source)
	var sample_shader := Shader.new()
	sample_shader.code = "shader_type canvas_item; void fragment(){ COLOR = texture(TEXTURE, UV); }"
	var binding = stage.bind_canvas_shader(stage.page_root().find("foil-a"), sample_shader, texture)
	await frames(8)
	var sample_frame := await capture_image()
	var sampled := pixel_hex(sample_frame, "mask-a", Vector2(60, 40))
	binding.release()
	if sampled != "ba65d3":
		push_error("The shader could not sample the supplied texture: " + sampled)
		get_tree().quit(1)
		return {}
	game.open("home")
	await frames(4)
	if stage.resource_counts().shader_bindings != 0:
		push_error("Shader bindings survived the page")
		get_tree().quit(1)
		return {}
	return states

func run_audit() -> void:
	game = get_tree().current_scene
	stage = game.get_node("Stage")
	await frames(4)
	var p04 := await audit_p04()
	if p04.is_empty():
		return
	var h03 := await audit_h03()
	if h03.is_empty():
		return
	var p04_file := FileAccess.open(output_dir.path_join("P04.json"), FileAccess.WRITE)
	p04_file.store_string(JSON.stringify(p04, "  ") + "\n")
	p04_file.close()
	var h03_file := FileAccess.open(output_dir.path_join("H03.json"), FileAccess.WRITE)
	h03_file.store_string(JSON.stringify(h03, "  ") + "\n")
	h03_file.close()
	print("YIO_DESKTOP_FRAMES_OK")
	get_tree().quit(0)
