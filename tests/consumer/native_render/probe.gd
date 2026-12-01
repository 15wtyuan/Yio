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
	var supplied := Image.create_empty(4, 4, false, Image.FORMAT_RGBA8)
	supplied.fill(Color("ba65d3"))
	binding_a = stage.bind_canvas_shader(image_a, FOIL, ImageTexture.create_from_image(supplied))
	binding_a.material.set_shader_parameter("sample_source", true)
	await capture("supplied", slots)
	a.unmount()
	await capture("unmounted", slots)
	a = left.mount("foil")
	binding_a = bind(a.find("foil"), "80b6a0")
	await capture("remounted", slots)
	stage.page_root().set_class("inverted", true)
	await capture("group-shader", slots)
	binding_a.material.set_shader_parameter("ink", Color("e3836e"))
	await capture("group-tint", slots)
	stage.close_page()
	await capture("closed")

func run() -> void:
	var args := OS.get_cmdline_user_args()
	output = args[0]
	for name: String in args.slice(1):
		match name:
			"paint": await paint()
			"type": await type_cases()
			"masks": await masks()
			"animation": await animation()
			"shaders": await shaders()
	print("YIO_RENDER ", JSON.stringify(readings))
	get_tree().quit()
