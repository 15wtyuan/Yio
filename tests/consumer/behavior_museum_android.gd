extends Node

# Only read the running game. All touches, key events, rotation and lifecycle changes come from adb.
var game
var stage
var serial := 0
var directory: String
var submitted := []
var changes := []
var previous_page := ""

func _ready() -> void:
	setup.call_deferred()

func setup() -> void:
	game = get_tree().current_scene
	stage = game.get_node("Stage")
	var session := "museum-%d-%d" % [OS.get_process_id(), Time.get_ticks_usec()]
	directory = "user://" + session
	DirAccess.make_dir_recursive_absolute(directory)
	print("YIO_MUSEUM_ANDROID ", session)

func _process(_dt: float) -> void:
	if not game or not stage:
		return
	if game.current != previous_page:
		previous_page = game.current
		if previous_page == "I02":
			var field = stage.page_root().find("limited")
			field.submitted.connect(func(value): submitted.append(value))
			field.value_changed.connect(func(value): changes.append(value))
	var request := directory.path_join("req%d" % (serial + 1))
	if FileAccess.file_exists(request):
		serial += 1
		var reply := directory.path_join("reply%d.json" % serial)
		var file := FileAccess.open(reply + ".tmp", FileAccess.WRITE)
		file.store_string(JSON.stringify(snapshot()))
		file.close()
		DirAccess.rename_absolute(reply + ".tmp", reply)

func snapshot() -> Dictionary:
	var page: String = game.current
	var size_ := get_viewport().get_visible_rect().size
	var root = stage.page_root()
	var data := {"page": page, "viewport": [size_.x, size_.y], "pid": OS.get_process_id(), "platform": OS.get_name(),
		"package_sha256": FileAccess.get_sha256(stage.assets.root.path_join("ui/museum.pkg.bin")),
		"renderer": RenderingServer.get_current_rendering_method(), "gpu": RenderingServer.get_video_adapter_name(),
		"scroll_y": root.scroll_position.y, "paused": game.paused, "resumed": game.resumed, "centers": {}}
	var ids: Array = {"home": ["group-E", "group-I", "open-E04", "open-I02", "search"],
		"E04": ["device-mark", "device-refresh", "open-home"], "I02": ["limited", "sample", "open-home"]}.get(page, [])
	var transform: Transform2D = stage.get_viewport().get_screen_transform() * stage.get_global_transform_with_canvas()
	for id in ids:
		var node = root.find(id)
		var center: Vector2 = transform * stage.design_to_local(node.rect.get_center())
		data.centers[id] = [roundi(center.x), roundi(center.y)]
	if page == "E04":
		data.device = {}
		for field in ["platform", "host", "package", "window", "life"]:
			data.device[field] = root.find("device-" + field).text
	elif page == "I02":
		var line = root.find("limited")
		data.editor = {"value": line.value, "selection": [line.selection.x, line.selection.y], "focus": line.focused,
			"composition": line.composition, "keyboard": DisplayServer.virtual_keyboard_get_height(),
			"submitted": submitted.duplicate(), "changes": changes.duplicate()}
	return data
