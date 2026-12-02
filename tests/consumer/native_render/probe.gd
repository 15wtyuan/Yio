extends Node

const UI := preload("res://addons/yio/nodes.gd")
const FOIL := preload("res://effects/foil.gdshader")

@onready var stage = $Stage
var output: String
var readings := {}

func _ready() -> void:
	run.call_deferred()

func capture(label: String, elements := {}) -> void:
	# Start immediately after the mutation. Godot advances the stage during this process frame.
	await get_tree().process_frame
	await RenderingServer.frame_post_draw
	var frame := get_viewport().get_texture().get_image()
	if frame.save_png(output.path_join(label + ".png")) != OK:
		get_tree().quit(3)
		return
	var rects := {}
	for key: String in elements:
		var rect: Rect2 = elements[key].rect
		rects[key] = [rect.position.x, rect.position.y, rect.size.x, rect.size.y]
	readings[label] = {"rects": rects, "counts": stage.resource_counts()}

func open(page: String) -> void:
	if not stage.load_page("res://yio/museum/%s.json" % page):
		get_tree().quit(2)

func elements(ids: Array) -> Dictionary:
	var boxes := {}
	for id: String in ids:
		boxes[id] = stage.page_root().find(id)
	return boxes

func black_backdrop() -> ColorRect:
	var backdrop := ColorRect.new()
	backdrop.color = Color.BLACK
	backdrop.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	add_child(backdrop)
	move_child(backdrop, 0)
	return backdrop

func paint() -> void:
	open("paint")
	var patch: UI.Element = stage.page_root().find("patch")
	var weight: UI.Element = stage.page_root().find("weight")
	await capture("paint-initial")
	await capture("paint-idle")
	patch.set_class("changed", true)
	weight.set_class("changed", true)
	await capture("paint")
	open("paint-fresh")
	await capture("paint-fresh")
	open("opacity")
	var backdrop := black_backdrop()
	var tiles := elements(["solid", "bitmap", "grad", "layered", "grad-anim"])
	await capture("opacity-full", tiles)
	for key: String in ["solid", "bitmap", "grad", "layered"]:
		tiles[key].set_class("half", true)
	await capture("opacity-half", tiles)
	for key: String in ["solid", "bitmap", "grad", "layered"]:
		tiles[key].set_class("half", false)
	stage.modulate = Color(1, 1, 1, 0.5)
	await capture("opacity-modulate", tiles)
	stage.modulate = Color.WHITE
	tiles["grad-anim"].set_class("faded", true)
	for i in 5:
		await get_tree().process_frame
	await capture("opacity-anim-mid", tiles)
	backdrop.queue_free()

func type_cases() -> void:
	open("T01")
	var fields := elements(["mixed", "weight", "fallback-symbol", "direct-symbol", "left", "center", "right", "font-reading"])
	await capture("font", fields)
	var reading: UI.Text = fields["font-reading"]
	var initial := reading.text
	reading.text = "New Ω Ж 龍"
	await capture("glyph-update", fields)
	reading.text = initial
	await capture("glyph-restored", fields)
	open("T02")
	var wrap := elements(["hard", "soft"])
	await capture("wrap", wrap)
	stage.page_root().find("sample").set_class("variant", true)
	await capture("wrap-wide", wrap)
	open("T03")
	var rich := elements(["passage"])
	await capture("rich", rich)
	stage.page_root().find("sample").set_class("variant", true)
	await capture("rich-wide", rich)
	open("T04")
	var paint := elements(["plain", "solid", "over", "stroke", "shadow", "line", "glow", "blur", "gradient", "combined"])
	var sample: UI.Element = stage.page_root().find("sample")
	await capture("T04-0", paint)
	sample.set_class("variant", true)
	await capture("T04-1", paint)
	sample.set_class("variant", false)
	await capture("T04-2", paint)

func masks() -> void:
	open("P05")
	var view := elements(["sample", "nested"])
	await capture("clip", view)
	view.sample.set_class("variant", true)
	await capture("polygon", view)
	view.sample.set_class("shift", true)
	await capture("shift", view)

func animation() -> void:
	open("A04")
	var sample: UI.Element = stage.page_root().find("sample")
	var view := elements(["plate", "art", "cost", "first-ink", "second-ink"])
	await capture("original", view)
	sample.set_class("variant", true)
	for i in 60:
		await get_tree().process_frame
	await capture("mid", view)
	sample.set_class("variant", false)
	await capture("reverse-first", view)
	for i in 110:
		await get_tree().process_frame
	await capture("reversed", view)
	sample.set_class("variant", true)
	for i in 160:
		await get_tree().process_frame
	await capture("gray", view)
	sample.set_class("faded", true)
	await capture("faded", view)
	sample.set_class("nested", true)
	await capture("nested", view)
	sample.set_class("chained", true)
	for i in 160:
		await get_tree().process_frame
	await capture("chain", view)

func bind(image: UI.Element, ink: String) -> RefCounted:
	var binding: RefCounted = stage.bind_canvas_shader(image, FOIL)
	binding.material.set_shader_parameter("ink", Color(ink))
	return binding

func composite_frame(label: String, layout: Transform2D) -> void:
	var frame: Dictionary = stage._document.advance(stage.size, 0.0)
	stage._canvas.apply(stage, stage.assets, frame, layout)
	await capture(label)
	var surfaces: Array = stage._canvas._groups.surfaces.values()
	readings[label].visible_groups = surfaces.filter(func(s): return s.visible).size()
	readings[label].nonempty_groups = surfaces.filter(func(s): return s.rect.has_area()).size()

func compositing() -> void:
	open("compositing")
	var backdrop := black_backdrop()
	var board: UI.Element = stage.page_root()
	var fields := elements(["gradient", "outline", "shadow", "glow"])
	await capture("ink-full", fields)
	stage.modulate.a = 0.5
	await capture("ink-half", fields)
	stage.modulate.a = 0
	await capture("ink-zero", fields)
	stage.modulate = Color.WHITE
	stage.set_process(false)
	var original_position: Vector2 = stage.position
	stage.position += Vector2(13.25, 6.75)
	var layout := Transform2D(Vector2(1.25, 0), Vector2(0, 1.25), Vector2(8.5, 11.0))
	await composite_frame("offset-direct", layout)
	board.set_class("filtered", true)
	await composite_frame("offset-nested", layout)
	stage.modulate.a = 0.5
	await composite_frame("offset-nested-half", layout)
	board.set_class("filtered", false)
	await composite_frame("offset-direct-half", layout)
	stage.modulate = Color.WHITE
	board.set_class("filtered", true)
	layout.origin.x += 1500
	await composite_frame("offscreen", layout)
	layout.origin.x -= 1500
	await composite_frame("onscreen", layout)
	var snap := get_viewport().gui_snap_controls_to_pixels
	get_viewport().gui_snap_controls_to_pixels = false
	stage.position += Vector2(0.375, 0.625)
	await composite_frame("unsnapped-nested", layout)
	board.set_class("filtered", false)
	await composite_frame("unsnapped-direct", layout)
	get_viewport().gui_snap_controls_to_pixels = snap
	stage.set_process(true)
	var anchor := Node3D.new()
	add_child(anchor)
	stage.position = original_position + Vector2(1500, 0)
	var billboard: RefCounted = stage.mount_in_world(board, anchor)
	var sprite := anchor.get_child(0) as Sprite3D
	for grouped in [false, true]:
		board.set_class("filtered", grouped)
		var label := "billboard-nested" if grouped else "billboard-direct"
		await capture(label)
		sprite.texture.get_image().save_png(output.path_join(label + "-texture.png"))
	billboard.release()
	stage.position = original_position
	await capture("billboard-released")
	anchor.queue_free()
	backdrop.queue_free()

func shaders() -> void:
	open("boards")
	var left: UI.Element = stage.page_root().find("left")
	var a := left.mount("foil")
	var b: UI.Element = stage.page_root().find("right").mount("foil")
	var image_a := a.find("foil")
	var binding_a := bind(image_a, "80b6a0")
	bind(b.find("foil"), "e5af57")
	var slots := {"a": left, "b": stage.page_root().find("right")}
	await capture("initial", slots)
	binding_a.material.set_shader_parameter("ink", Color("e3836e"))
	await capture("tinted", slots)
	var rejected: RefCounted = stage.bind_canvas_shader(image_a, FOIL, ImageTexture.new())
	await capture("invalid-source", slots)
	readings["invalid-source"].rejected = rejected == null
	# Exercise the native setter rejecting a live element that cannot hold an image.
	var candidate = stage.CanvasShader.new()
	readings["invalid-source"].native_rejected = not candidate.attach(left, FOIL, null)
	binding_a.material.set_shader_parameter("ink", Color(0.8, 0.2, 0.3, 0.5))
	await capture("shader-alpha", slots)
	binding_a.release()
	await capture("released", slots)
	image_a.set_image("cache-samples/a.png")
	await capture("atlas-a", slots)
	image_a.set_image("cache-samples/b.png")
	await capture("atlas-b", slots)
	image_a.set_class("hidden", true)
	await capture("hidden", slots)
	image_a.set_class("hidden", false)
	await capture("shown", slots)
	binding_a = bind(image_a, "e3836e")
	await capture("rebound", slots)
	image_a.set_class("hidden", true)
	await capture("shader-hidden", slots)
	image_a.set_class("hidden", false)
	await capture("shader-shown", slots)
	var supplied := Image.create_empty(1, 1, false, Image.FORMAT_RGBA8)
	supplied.fill(Color("ba65d3"))
	binding_a = stage.bind_canvas_shader(image_a, FOIL, ImageTexture.create_from_image(supplied))
	binding_a.material.set_shader_parameter("sample_source", true)
	await capture("supplied", slots)
	readings.supplied.view_size = [binding_a._view.size.x, binding_a._view.size.y]
	a.unmount()
	await capture("unmounted", slots)
	a = left.mount("foil")
	binding_a = bind(a.find("foil"), "80b6a0")
	await capture("remounted", slots)
	stage.page_root().set_class("inverted", true)
	await capture("group-shader", slots)
	binding_a.material.set_shader_parameter("ink", Color("e3836e"))
	await capture("group-tint", slots)
	var owner: UI.Element = stage.page_root()
	var view: SubViewport = binding_a._view
	owner.set_class("hidden", true)
	await capture("group-hidden")
	readings["group-hidden"].disabled = view.render_target_update_mode == SubViewport.UPDATE_DISABLED
	owner.set_class("hidden", false)
	await capture("group-shown", slots)
	stage.close_page()
	var stopped := view.render_target_update_mode == SubViewport.UPDATE_DISABLED and view.is_queued_for_deletion()
	await capture("closed")
	readings.closed.stopped = stopped
	open("boards")
	var old_root: UI.Element = stage.page_root()
	old_root.set_class("inverted", true)
	var old_binding := bind(old_root.find("left").mount("foil").find("foil"), "80b6a0")
	await capture("before-switch")
	var old_view: SubViewport = old_binding._view
	var callback := {}
	old_binding.released.connect(func():
		callback.bindings = stage.resource_counts().shader_bindings
		callback.disabled = old_view.render_target_update_mode == SubViewport.UPDATE_DISABLED
		callback.retired = not old_root.is_live()
		open("opacity"))
	open("boards")
	# The page opened by the released signal owns the next frame.
	await capture("switched", elements(["grad"]))
	readings.switched.callback = callback
	open("boards")
	left = stage.page_root().find("left")
	image_a = left.mount("foil").find("foil")
	image_a.set_image("cache-samples/a.png")
	binding_a = bind(image_a, "80b6a0")
	var section := preload("res://effects/section.tscn")
	var model := section.instantiate()
	var native: RefCounted = stage.bind_native_scene(image_a, model)
	binding_a.release()
	await capture("native-over-shader", {"a": left})
	binding_a = bind(image_a, "e3836e")
	native.release()
	await capture("shader-over-native", {"a": left})
	readings["shader-over-native"].freed = not is_instance_valid(model)
	model = section.instantiate()
	native = stage.bind_native_scene(image_a, model)
	model.queue_free()
	await capture("native-content-freed", {"a": left})
	stage.close_page()
	await retry_native_scene(section, "old-released")
	await retry_native_scene(section, "scene-ready")

func retry_native_scene(section: PackedScene, close_on: String) -> void:
	open("boards")
	var slot = stage.page_root().find("left").mount("foil").find("foil")
	var candidate := section.instantiate() as Node3D
	if close_on == "old-released":
		var previous: RefCounted = stage.bind_native_scene(slot, section.instantiate())
		previous.released.connect(stage.close_page, CONNECT_ONE_SHOT)
	else:
		candidate.ready.connect(stage.close_page, CONNECT_ONE_SHOT)
	var result: RefCounted = stage.bind_native_scene(slot, candidate)
	var detached := is_instance_valid(candidate) and candidate.get_parent() == null and not candidate.is_queued_for_deletion()
	for i in 3:
		await get_tree().process_frame
	var survived := is_instance_valid(candidate) and candidate.get_parent() == null and not candidate.is_queued_for_deletion()
	open("boards")
	var left: UI.Element = stage.page_root().find("left")
	var retried: RefCounted
	if survived:
		retried = stage.bind_native_scene(left.mount("foil").find("foil"), candidate)
	var label := "native-retry-" + close_on
	await capture(label, {"a": left})
	readings[label].ownership = [result == null, detached, survived, retried != null]
	stage.close_page()

func run() -> void:
	var args := OS.get_cmdline_user_args()
	output = args[0]
	for name: String in args.slice(1):
		match name:
			"paint": await paint()
			"type": await type_cases()
			"masks": await masks()
			"animation": await animation()
			"compositing": await compositing()
			"shaders": await shaders()
	print("YIO_RENDER ", JSON.stringify(readings))
	get_tree().quit()
