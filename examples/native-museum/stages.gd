extends Node

const UI := preload("res://addons/yio/nodes.gd")
const Stage := preload("res://addons/yio/stage.tscn")
const Section := preload("res://effects/section.tscn")
const IDS := ["open-home", "reset", "switch-stage", "switch-scene", "pause-world", "switch-package", "stage-hit"]
var game
var base
var overlay
var scene_binding
var package
var template
var chip
var host_button := Button.new()
var mirrors := []
var base_hits := 0
var top_hits := 0
var host_hits := 0
var loads := 0
var package_state := "子包已卸载"
var previous_mode: ProcessMode
var was_paused := false

func bind(owner_game) -> void:
	game = owner_game
	base = game.stage
	previous_mode = game.process_mode
	was_paused = get_tree().paused
	game.process_mode = Node.PROCESS_MODE_ALWAYS
	overlay = Stage.instantiate()
	overlay.stage_order = base.stage_order + 1
	overlay.page_path = "res://yio/museum/stage-overlay.json"
	add_child(overlay)
	var page = base.page_root()
	for id in IDS:
		mirrors.append([page.find(id), overlay.page_root().find("overlay-" + id)])
	overlay.activated.connect(func(id): action(id.trim_prefix("overlay-"), true))
	base.accepts_input = false
	var layer := CanvasLayer.new()
	layer.layer = 16
	add_child(layer)
	page.find("host-control").style.opacity = 0.0
	host_button.text = "Native"
	layer.add_child(host_button)
	host_button.pressed.connect(func():
		host_hits += 1
		read_host())
	mount_scene()
	align()
	read()
	read_host()

func align() -> void:
	for pair in mirrors:
		var rect: Rect2 = pair[0].rect
		var target = pair[1]
		if target.rect != rect:
			target.style.left = UI.Length.px(rect.position.x)
			target.style.top = UI.Length.px(rect.position.y)
			target.style.width = UI.Length.px(rect.size.x)
			target.style.height = UI.Length.px(rect.size.y)
	var slot: Rect2 = base.page_root().find("host-control").rect
	host_button.position = base.design_to_viewport(slot.position)
	host_button.size = base.design_to_viewport(slot.end) - host_button.position

func _process(_dt: float) -> void:
	if not is_queued_for_deletion() and overlay:
		align()

func mount_scene() -> void:
	var model := Section.instantiate()
	model.process_mode = Node.PROCESS_MODE_PAUSABLE
	scene_binding = base.bind_native_scene(base.page_root().find("native-slot"), model)
	var piece := model.get_node("Piece")
	var motion := piece.create_tween().set_loops()
	for pair in [[.14, .55], [-.14, 1.1], [0., .55]]:
		motion.tween_property(piece, "position:x", pair[0], pair[1])

func action(id: String, upper: bool) -> void:
	match id:
		"open-home": game.open("home")
		"reset": game.open("H01")
		"stage-hit":
			if upper:
				top_hits += 1
			else:
				base_hits += 1
			read()
		"switch-stage":
			overlay.accepts_input = not overlay.accepts_input
			base.accepts_input = not overlay.accepts_input
			read()
		"switch-scene":
			if scene_binding:
				scene_binding.release()
				scene_binding = null
			else:
				mount_scene()
			read()
		"pause-world":
			get_tree().paused = not get_tree().paused
			read_host()
		"switch-package":
			if package:
				base.unload_package("host-swatch")
				package = null
				chip.style.background_color = Color("#80b6a0")
				var stale = template.instantiate()
				if stale:
					stale.dispose()
					package_state = "子包已卸载 · 旧模板仍可创建"
				else:
					package_state = "子包已卸载 · 旧实例可修改 / 旧模板已拒绝"
			else:
				package = base.load_package("host-swatch", FileAccess.get_file_as_bytes(base.assets.root.path_join("ui/swatch.pkg.bin")))
				template = package.get_template("chip")
				if chip:
					chip.dispose()
				chip = template.instantiate()
				base.page_root().find("package-host").add_child(chip)
				loads += 1
				package_state = "host-swatch 已载入 · 新模板 %d" % loads
			read_host()

func read() -> void:
	base.set_text("stage-reading", "底层 %d  /  上层 %d  ·  输入 %s  ·  场景 %d" % [
		base_hits, top_hits, "上层" if overlay.accepts_input else "底层", base.resource_counts().world_bindings])

func read_host() -> void:
	base.set_text("host-reading", "世界%s  ·  原生点击 %d  ·  %s" % ["已暂停" if get_tree().paused else "运行中", host_hits, package_state])

func release() -> void:
	overlay.accepts_input = false
	overlay.close_page()
	base.accepts_input = true
	get_tree().paused = was_paused
	game.process_mode = previous_mode
	queue_free()
