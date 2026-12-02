extends Node

const Stage := preload("res://addons/yio/stage.tscn")
const Section := preload("res://effects/section.tscn")
const SIZES := {"wide": Vector2i(960, 540), "narrow": Vector2i(560, 780), "square": Vector2i(640, 640)}
var output: String
var errors: Array = []
var hits: Array = []

func check(ok: bool, label: String) -> void:
	if not ok:
		errors.append(label)

func pair(v: Vector2) -> Array:
	return [v.x, v.y]

func open_stage(parent: Node, page: String):
	var stage = Stage.instantiate()
	stage.page_path = ""
	parent.add_child(stage)
	check(stage.load_page("res://yio/museum/%s.json" % page), "load " + page)
	return stage

func view(dimensions: Vector2i) -> SubViewport:
	var viewport := SubViewport.new()
	viewport.world_2d = World2D.new()
	viewport.render_target_update_mode = SubViewport.UPDATE_ALWAYS
	viewport.size = dimensions
	add_child(viewport)
	return viewport

func wait_frames() -> void:
	for i in 4:
		await get_tree().process_frame

func capture(viewport: Viewport, label: String) -> Image:
	await wait_frames()
	await RenderingServer.frame_post_draw
	var frame := viewport.get_texture().get_image()
	check(frame.save_png(output.path_join(label + ".png")) == OK, label + " screenshot")
	return frame

func button_edge(viewport: Viewport, point: Vector2, down: bool) -> void:
	var event := InputEventMouseButton.new()
	event.position = point
	event.button_index = MOUSE_BUTTON_LEFT
	event.button_mask = MOUSE_BUTTON_MASK_LEFT if down else 0
	event.pressed = down
	viewport.push_input(event, true)

func click(viewport: Viewport, point: Vector2) -> void:
	var motion := InputEventMouseMotion.new()
	motion.position = point
	viewport.push_input(motion, true)
	for down in [true, false]:
		button_edge(viewport, point, down)
	await wait_frames()

func adaptation() -> Dictionary:
	var viewport := view(SIZES.wide)
	var stage = open_stage(viewport, "L04")
	stage.set_safe_insets(Vector4(24, 18, 12, 10))
	var page = stage.page_root()
	var button = page.find("mode-letterbox")
	button.clicked.connect(func(): hits.append("mode-letterbox"))
	var downs := []
	button.pointer_event.connect(func(gesture, _target, position, _contact, _button):
		if gesture == "down":
			downs.append(pair(position)))
	var rows := {}
	for preset: String in SIZES:
		viewport.size = SIZES[preset]
		await wait_frames()
		for mode in ["letterbox", "fit-width", "fit-height"]:
			stage.set_adapt_mode(mode)
			var key := "%s-%s" % [preset, mode]
			await wait_frames()
			var sample: Vector2 = button.rect.position + Vector2(8, 8)
			var point: Vector2 = stage.design_to_viewport(sample).round()
			hits.clear()
			downs.clear()
			await click(viewport, point)
			var frame := await capture(viewport, "L04-" + key)
			var rgb := frame.get_pixelv(Vector2i(point)).to_html(false)
			var outer: Rect2 = page.find("safe-box").rect
			var inner: Rect2 = page.find("safe-inner").rect
			var lengths := []
			for id in ["vw", "vh", "vmin", "vmax"]:
				lengths.append(page.find(id).rect.size.x)
			var origin: Vector2 = stage.design_to_viewport(Vector2.ZERO)
			rows[key] = {"root": pair(page.rect.size), "origin": pair(origin),
				"scale": stage.design_to_viewport(Vector2.RIGHT).x - origin.x,
				"titleFontPx": stage.element("viewport-title").font_size, "lengths": lengths,
				"box": pair(outer.position) + pair(outer.size),
				"safe": pair(inner.position - outer.position) + pair(outer.end - inner.end),
				"design": pair(sample), "pixel": pair(point), "rgb": rgb,
				"roundTrip": pair(stage.viewport_to_design(point)), "down": downs.duplicate(), "click": hits.duplicate()}
	viewport.queue_free()
	await wait_frames()
	return rows

func hitpoint(stage, id: String) -> Vector2:
	return stage.design_to_viewport(stage.page_root().find(id).rect.position + Vector2(10, 10)).round()

func sample_slot(stage, name: String) -> String:
	var point: Vector2 = stage.design_to_viewport(stage.page_root().find("native-slot").rect.get_center())
	var frame := await capture(get_viewport(), name)
	return frame.get_pixelv(Vector2i(point)).to_html(false)

func stage_stack() -> Dictionary:
	var base = open_stage(self, "H01")
	var button = base.page_root().find("stage-hit")
	button.clicked.connect(func(): hits.append("base"))
	var secondary := view(Vector2i(640, 480))
	var independent = open_stage(secondary, "H01")
	independent.page_root().find("stage-hit").clicked.connect(func(): hits.append("other-viewport"))
	var rows := []
	for cycle in 3:
		var top = open_stage(self, "H01")
		var upper = top.page_root().find("stage-hit")
		upper.clicked.connect(func(): hits.append("top"))
		top.modulate = Color(1, 0, 1)
		top.stage_order = 1
		var point := hitpoint(base, "stage-hit")
		var frame := await capture(get_viewport(), "H01-top-%d" % cycle)
		var top_color := frame.get_pixelv(Vector2i(point)).to_html(false)
		hits.clear()
		await click(get_viewport(), point)
		await click(secondary, hitpoint(independent, "stage-hit"))
		top.accepts_input = false
		await click(get_viewport(), point)
		top.accepts_input = true
		base.stage_order = 2
		frame = await capture(get_viewport(), "H01-base-%d" % cycle)
		var base_color := frame.get_pixelv(Vector2i(point)).to_html(false)
		await click(get_viewport(), point)
		base.stage_order = 0
		var prior_events := hits.size()
		button_edge(get_viewport(), point, true)
		await wait_frames()
		top.accepts_input = false
		button_edge(get_viewport(), point, false)
		await wait_frames()
		var release_hits := hits.slice(prior_events)
		upper.focus()
		var denied_focus: bool = not upper.focused and not top.has_focus()
		await click(get_viewport(), point)
		var next_hits := hits.slice(prior_events)
		hits.resize(prior_events)
		top.accepts_input = true
		top.load_page("res://yio/museum/stage-overlay.json")
		await wait_frames()
		await click(get_viewport(), point)
		var visits := hits.duplicate()
		top.queue_free()
		await wait_frames()
		await click(get_viewport(), point)
		var slot = base.page_root().find("native-slot")
		var model = Section.instantiate()
		var mount = base.bind_native_scene(slot, model)
		check(mount != null, "native mount")
		var mounted := await sample_slot(base, "H01-mounted-%d" % cycle)
		var mounted_count: int = base.resource_counts().world_bindings
		mount.release()
		mount.release()
		var restored := await sample_slot(base, "H01-restored-%d" % cycle)
		check(not is_instance_valid(model), "released native scene")
		model = Section.instantiate()
		mount = base.bind_native_scene(slot, model)
		var remounted := await sample_slot(base, "H01-remounted-%d" % cycle)
		base.close_page()
		await wait_frames()
		rows.append({"topRgb": top_color, "baseRgb": base_color, "point": pair(point),
			"hitsBeforeClose": visits, "hits": hits.duplicate(),
			"midPressRelease": release_hits, "newOwnerClick": next_hits, "deniedFocus": denied_focus,
			"mounted": mounted, "restored": restored, "remounted": remounted,
			"mountedCount": mounted_count, "closed": base.resource_counts(),
			"staleSubscriptions": upper.clicked.get_connections().size() + button.clicked.get_connections().size(),
			"survivingScenes": base.find_children("*", "SubViewport", true, false).size()})
		check(not is_instance_valid(model) and not upper.is_live() and not button.is_live(), "retired stage and scene")
		base.load_page("res://yio/museum/H01.json")
		button = base.page_root().find("stage-hit")
		button.clicked.connect(func(): hits.append("base"))
	base.queue_free()
	secondary.queue_free()
	await wait_frames()
	return {"cycles": rows, "transitions": await stack_transitions(),
		"drawOrder": await draw_order(), "ySort": await y_order()}

func colored_stage(parent: Node, label: String):
	var stage = open_stage(parent, "H01")
	stage.page_root().find("stage-hit").clicked.connect(func(): hits.append(label))
	if label == "overlay":
		stage.modulate = Color(1, 0, 1)
	return stage

func observe_owner(viewport: Viewport, point: Vector2, state: String) -> Dictionary:
	var frame := await capture(viewport, "H01-" + state)
	hits.clear()
	await click(viewport, point)
	return {"rgb": frame.get_pixelv(Vector2i(point)).to_html(false), "clicks": hits.duplicate(), "point": pair(point)}

func y_order() -> Dictionary:
	var viewport := view(SIZES.wide)
	var parent := Control.new()
	parent.mouse_filter = Control.MOUSE_FILTER_IGNORE
	parent.y_sort_enabled = true
	viewport.add_child(parent)
	parent.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	var base = colored_stage(parent, "base")
	var overlay = colored_stage(parent, "overlay")
	var point := hitpoint(base, "stage-hit")
	var rows := {}
	base.position.y = 4
	rows["first-lower"] = await observe_owner(viewport, point, "y-first-lower")
	base.position.y = 0
	overlay.position.y = 4
	rows["last-lower"] = await observe_owner(viewport, point, "y-last-lower")
	overlay.position.y = 0
	rows["equal"] = await observe_owner(viewport, point, "y-equal")
	viewport.gui_snap_controls_to_pixels = true
	base.position.y = 0.375
	overlay.position.y = 0.25
	rows["snapped-tie"] = await observe_owner(viewport, point, "y-snapped-tie")
	overlay.position.y = 0
	parent.y_sort_enabled = false
	base.position.y = 4
	rows["disabled"] = await observe_owner(viewport, point, "y-disabled")
	base.queue_free()
	await wait_frames()

	var nested := Control.new()
	nested.mouse_filter = Control.MOUSE_FILTER_IGNORE
	nested.y_sort_enabled = true
	parent.add_child(nested)
	parent.move_child(nested, 0)
	nested.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	nested.scale.y = 2
	base = colored_stage(nested, "base")
	base.scale.y = 0.5
	base.position.y = -2
	parent.y_sort_enabled = true
	# The inner origin is y + 2 * (-2) in the outer sort, keeping both buttons under the same pixel.
	nested.position.y = 3
	rows["nested-minus-one"] = await observe_owner(viewport, point, "y-nested-minus-one")
	nested.position.y = 8
	rows["nested-four"] = await observe_owner(viewport, point, "y-nested-four")
	nested.queue_free()
	overlay.queue_free()
	await wait_frames()

	base = colored_stage(parent, "base")
	base.y_sort_enabled = true
	overlay = colored_stage(base, "overlay")
	overlay.position.y = -4
	rows["child-above-origin"] = await observe_owner(viewport, point, "y-child-above-origin")
	overlay.position.y = 4
	rows["child-below-origin"] = await observe_owner(viewport, point, "y-child-below-origin")
	viewport.size = Vector2i(960, 640)
	base.set_safe_insets(Vector4(0, 16, 0, 0))
	base.set_adapt_mode("letterbox")
	await wait_frames()
	check(is_equal_approx(base.design_to_viewport(Vector2.ZERO).y, 16.0), "letterbox page origin")
	point = Vector2(252, 265)
	overlay.position.y = 12
	rows["child-above-page"] = await observe_owner(viewport, point, "y-child-above-page")
	overlay.position.y = 20
	rows["child-below-page"] = await observe_owner(viewport, point, "y-child-below-page")
	viewport.queue_free()
	await wait_frames()
	return rows

func draw_order() -> Dictionary:
	var viewport := view(SIZES.wide)
	var base = colored_stage(viewport, "base")
	var parent := Control.new()
	parent.mouse_filter = Control.MOUSE_FILTER_IGNORE
	viewport.add_child(parent)
	parent.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	var overlay = colored_stage(parent, "overlay")
	var point := hitpoint(base, "stage-hit")
	overlay.visibility_layer = 2
	viewport.canvas_cull_mask = 1
	var rows := {"stage-culled": await observe_owner(viewport, point, "stage-culled")}
	viewport.canvas_cull_mask = 3
	rows["stage-included"] = await observe_owner(viewport, point, "stage-included")
	parent.visibility_layer = 3
	viewport.canvas_cull_mask = 2
	rows["only-layer-two"] = await observe_owner(viewport, point, "only-layer-two")
	parent.visibility_layer = 2
	overlay.visibility_layer = 1
	viewport.canvas_cull_mask = 1
	rows["ancestor-culled"] = await observe_owner(viewport, point, "ancestor-culled")
	viewport.canvas_cull_mask = 0
	rows["all-culled"] = await observe_owner(viewport, point, "all-culled")

	viewport.queue_free()
	await wait_frames()
	viewport = view(SIZES.wide)
	var siblings := Control.new()
	siblings.mouse_filter = Control.MOUSE_FILTER_IGNORE
	viewport.add_child(siblings)
	siblings.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	base = colored_stage(siblings, "base")
	overlay = colored_stage(base, "overlay")
	overlay.show_behind_parent = true
	rows["behind-parent"] = await observe_owner(viewport, point, "behind-parent")
	overlay.show_behind_parent = false
	rows["in-front-of-parent"] = await observe_owner(viewport, point, "in-front-of-parent")
	overlay.queue_free()
	await wait_frames()
	overlay = colored_stage(siblings, "overlay")
	overlay.show_behind_parent = true
	rows["sibling-behind-parent"] = await observe_owner(viewport, point, "sibling-behind-parent")

	viewport.queue_free()
	await wait_frames()
	viewport = view(SIZES.wide)
	var layer_a := CanvasLayer.new()
	var layer_b := CanvasLayer.new()
	viewport.add_child(layer_a)
	viewport.add_child(layer_b)
	base = colored_stage(layer_a, "base")
	overlay = colored_stage(layer_b, "overlay")
	rows["equal-canvases"] = await observe_owner(viewport, point, "equal-canvases")
	# A CanvasItem's z index orders items on its own canvas.
	var lower = base if rows["equal-canvases"].rgb == "4d0067" else overlay
	lower.z_index = 32
	rows["raise-lower-item"] = await observe_owner(viewport, point, "raise-lower-item")
	viewport.move_child(layer_a, layer_b.get_index())
	rows["reorder-canvases"] = await observe_owner(viewport, point, "reorder-canvases")
	viewport.queue_free()
	await wait_frames()
	return rows

func stack_transitions() -> Dictionary:
	var viewport := view(SIZES.wide)
	viewport.process_mode = Node.PROCESS_MODE_ALWAYS
	var paused_stage = open_stage(viewport, "H01")
	paused_stage.process_mode = Node.PROCESS_MODE_PAUSABLE
	paused_stage.accepts_input = false
	var parent := Control.new()
	parent.mouse_filter = Control.MOUSE_FILTER_IGNORE
	viewport.add_child(parent)
	parent.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	var base = open_stage(parent, "H01")
	var overlay = open_stage(viewport, "H01")
	var button = base.page_root().find("stage-hit")
	hits.clear()
	button.clicked.connect(func(): hits.append("base"))
	overlay.page_root().find("stage-hit").clicked.connect(func(): hits.append("overlay"))
	await wait_frames()
	var point := hitpoint(base, "stage-hit")
	get_tree().paused = true
	await click(viewport, point)
	parent.z_index = 2
	await click(viewport, point)
	get_tree().paused = false
	var state := {"pausedHits": hits.duplicate()}
	overlay.stage_order = 3
	overlay.queue_free()
	button.focus()
	state.focusAfterQueueFree = button.focused and base.has_focus()

	var target := Node3D.new()
	viewport.add_child(target)
	var retiring = open_stage(viewport, "H02")
	retiring.page_root().released.connect(func():
		state.reopenDuringClose = retiring.load_page("res://yio/museum/H02.json"))
	retiring.close_page()
	viewport.remove_child(retiring)
	state.detachedLoad = retiring.load_page("res://yio/museum/H02.json")
	viewport.add_child(retiring)
	retiring.page_root().released.connect(func():
		state.reopenDuringExit = retiring.load_page("res://yio/museum/H02.json")
		if state.reopenDuringExit:
			retiring.mount_in_world(retiring.page_root().find("world-plate"), target))
	retiring.queue_free()
	await wait_frames()
	state.stageDestroyed = not is_instance_valid(retiring)
	state.remainingWorldChildren = target.get_child_count()
	viewport.queue_free()
	await wait_frames()
	return state

func projection() -> Dictionary:
	var stage = open_stage(self, "H02")
	var camera := Camera3D.new()
	camera.position.z = 5
	camera.projection = Camera3D.PROJECTION_ORTHOGONAL
	camera.size = 4
	add_child(camera)
	var target := Node3D.new()
	add_child(target)
	var pin = stage.page_root().find("world-pin")
	var plate = stage.page_root().find("world-plate")
	var follow = stage.follow_world(pin, target, camera, Vector2(-6, -26))
	var billboard = stage.mount_in_world(plate, target, 0.0074)
	check(follow != null and billboard != null, "world bindings")
	var rows := {}
	for state in ["initial", "move-camera", "move-target", "adapted", "target-out", "target-behind", "return", "target-destroy"]:
		match state:
			"move-camera": camera.position.x = 0.64
			"move-target": target.position = Vector3(1.2, -0.2, 0)
			"adapted":
				stage.position = Vector2(13, 9)
				stage.scale = Vector2(0.92, 0.92)
				stage.set_safe_insets(Vector4(24, 18, 12, 10))
				stage.set_adapt_mode("letterbox")
			"target-out": target.position.x = 20
			"target-behind": target.position = Vector3(0, 0, 8)
			"return":
				camera.position.x = 0
				target.position = Vector3.ZERO
				stage.position = Vector2.ZERO
				stage.scale = Vector2.ONE
				stage.set_adapt_mode("fit-width")
			"target-destroy": target.queue_free()
		var frame := await capture(get_viewport(), "H02-" + state)
		var row := {"bindings": stage.resource_counts().world_bindings,
			"pin": pair(stage.design_to_viewport(pin.rect.position))}
		if state in ["initial", "move-camera", "move-target", "adapted", "return"]:
			var center := camera.unproject_position(target.global_position)
			row.merge({"center": pair(center), "plateRgb": frame.get_pixelv(Vector2i(center)).to_html(false),
				"pinRgb": frame.get_pixelv(Vector2i(center + Vector2(0, -20))).to_html(false)})
		rows[state] = row
	check(not is_instance_valid(target), "target freed")
	stage.close_page()
	await wait_frames()
	check(stage.find_children("*", "SubViewport", true, false).is_empty(), "world viewport released")
	stage.queue_free()
	camera.queue_free()
	await wait_frames()
	return rows

func _ready() -> void:
	run.call_deferred()

func run() -> void:
	output = OS.get_cmdline_user_args()[0]
	var l04 := await adaptation()
	var h01 := await stage_stack()
	var h02 := await projection()
	print("YIO_STAGES ", JSON.stringify({"L04": l04, "H01": h01, "H02": h02, "errors": errors}))
	get_tree().quit()
