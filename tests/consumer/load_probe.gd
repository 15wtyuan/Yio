extends Node

# Loads Yio pages in a real game process and writes what the stage reports.
# tools/load-check.py installs this as an autoload; the request path follows "--" on the command line.

var _request: Dictionary
var _failures: Array[Dictionary] = []

func _ready() -> void:
	# The stage loads its default page from _ready. Autoloads are made ready before the main scene,
	# so this is the last moment to hear that load.
	var scene := get_tree().current_scene
	if scene != null and scene.has_signal("load_failed"):
		scene.load_failed.connect(_record_failure)
	run.call_deferred()

func _record_failure(path: String, reason: String) -> void:
	_failures.append({"path": path, "reason": reason})

func run() -> void:
	var args := OS.get_cmdline_user_args()
	_request = JSON.parse_string(FileAccess.get_file_as_string(args[0]))
	var tree := get_tree()
	var root := tree.root
	# The dummy display reports 64x64 even when --resolution is supplied.
	var size: Array = _request.get("size", [760, 400])
	root.content_scale_size = Vector2i(size[0], size[1])
	root.content_scale_mode = Window.CONTENT_SCALE_MODE_CANVAS_ITEMS
	root.content_scale_aspect = Window.CONTENT_SCALE_ASPECT_IGNORE
	var result := {"scene": _request.get("scene", "fresh")}
	if _request.has("pck"):
		result.pck_loaded = ProjectSettings.load_resource_pack(_request["pck"])
	if _request.has("files"):
		result.files = {}
		for path: String in _request.files:
			result.files[path] = FileAccess.file_exists(path)
	var stage: Control = tree.current_scene as Control
	if result.scene != "default":
		stage = load("res://addons/yio/stage.tscn").instantiate()
		stage.page_path = ""
		stage.load_failed.connect(_record_failure)
		add_child(stage)
	await tree.process_frame
	if stage == null or not stage.has_signal("load_failed") or not stage.has_method("load_page"):
		_finish({"error": "no Yio stage to load " + str(_request.get("path", "")), "scene": result.scene}, 5)
		return
	if result.scene != "default":
		result.path = _request["path"]
		result.loaded = stage.load_page(_request["path"])
	await tree.process_frame
	result.page_path = stage.page_path
	if result.scene == "default":
		result.loaded = _failures.is_empty()
	result.reason = _failures[0].reason if not _failures.is_empty() else ""
	result.failures = _failures
	result.viewport = [root.get_visible_rect().size.x, root.get_visible_rect().size.y]
	result.stage = [stage.size.x, stage.size.y]
	if stage.get("assets") != null and stage.assets.manifest is Dictionary:
		result.design = stage.assets.manifest.get("design")
		result.match_mode = stage.assets.manifest.get("match_mode")
	result.elements = {}
	for id: String in _request.get("ids", []):
		var found: Dictionary = stage.element(id)
		if not found.is_empty():
			var rect: Rect2 = found.rect
			result.elements[id] = {"tag": found.tag, "text": found.text, "rect": [rect.position.x, rect.position.y, rect.size.x, rect.size.y],
				"background": found.background.to_html(false), "color": found.color.to_html(false)}
	if _request.has("capture") and result.loaded:
		await RenderingServer.frame_post_draw
		var image := root.get_texture().get_image()
		if image == null or image.save_png(_request["capture"]) != OK:
			_finish({"error": "could not save " + str(_request["capture"]), "scene": result.scene}, 3)
			return
		result.image = [image.get_width(), image.get_height()]
		result.pixels = _sample(image, stage.size, result.elements, _request.get("samples", {}))
		if _request.has("second_capture"):
			await tree.create_timer(_request.repeat_ms / 1000.0).timeout
			await RenderingServer.frame_post_draw
			if root.get_texture().get_image().save_png(_request.second_capture) != OK:
				_finish({"error": "could not save " + str(_request.second_capture)}, 3)
				return
	_finish(result)

func _sample(image: Image, stage: Vector2, elements: Dictionary, samples: Dictionary) -> Dictionary:
	# "<id>.<name>" samples sit inside that element's rectangle; "center" picks its middle on that axis.
	var pixels := {}
	var scale := Vector2(image.get_size()) / stage
	for key: String in samples:
		var id := key.split(".")[0]
		if not elements.has(id):
			continue
		var rect: Array = elements[id].rect
		var spec: Array = samples[key]
		var point := Vector2.ZERO
		for axis in 2:
			var offset = spec[axis]
			point[axis] = rect[axis] + (rect[axis + 2] / 2.0 if offset is String else float(offset))
		if Rect2i(Vector2i.ZERO, image.get_size()).has_point(Vector2i(point * scale)):
			pixels[key] = image.get_pixelv(Vector2i(point * scale)).to_html(false)
	return pixels

func _finish(result: Dictionary, code := 0) -> void:
	var out := FileAccess.open(_request["out"], FileAccess.WRITE)
	if out == null:
		push_error("YIO_PROBE could not write " + str(_request["out"]))
		code = 4
	else:
		out.store_string(JSON.stringify(result, "  "))
	print("YIO_RESULT " + JSON.stringify(result))
	get_tree().quit(code)
