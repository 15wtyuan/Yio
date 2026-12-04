extends Node

const UI := preload("res://addons/yio/nodes.gd")
var game
var stage
var world: Node3D
var camera: Camera3D
var meters := []
var anchors: Array[Node3D] = []
var follows := []
var serial := 0
var last_timing := ""
var comparison := {}
var profile := {}
var busy := false

func bind(owner_game, page: String) -> void:
	game = owner_game
	stage = game.stage
	var root = stage.page_root()
	match page:
		"E05":
			root.find("start-profile").clicked.connect(start_profile)
			if not profile.is_empty():
				show_profile()
		"E08":
			last_timing = ""
			comparison = {}
			root.find("toggle-half").clicked.connect(toggle_half)
			root.find("cycle-follow").clicked.connect(cycle_follow)
			stage.call_after_layout(func():
				build_meters()
				restart())

func leave() -> void:
	serial += 1
	if is_instance_valid(world):
		world.queue_free()
	world = null
	camera = null
	meters.clear()
	follows.clear()
	anchors.clear()

func build_meters() -> void:
	world = Node3D.new()
	add_child(world)
	camera = Camera3D.new()
	camera.projection = Camera3D.PROJECTION_ORTHOGONAL
	camera.size = 4
	camera.position.z = 5
	world.add_child(camera)
	camera.current = true
	var bench = stage.page_root().find("stress-bench")
	var template = bench.get_template("meter")
	var box: Rect2 = bench.rect
	for i in 500:
		var anchor := Node3D.new()
		world.add_child(anchor)
		var pixel := box.position + Vector2(8 + (i % 25) * (box.size.x - 40) / 25, 4 + floori(i / 25.0) * (box.size.y - 8) / 20)
		anchor.global_position = camera.project_position(stage.design_to_viewport(pixel), 5)
		var meter = template.instantiate()
		bench.add_child(meter)
		meter.find("fill").style.width = UI.Length.px(4 + (i * 7) % 21)
		meters.append(meter)
		anchors.append(anchor)
		follows.append(stage.follow_world(meter, anchor, camera))

func toggle_half() -> void:
	if meters.is_empty():
		return
	var display := "flex" if meters[1].style.display == "none" else "none"
	for i in range(1, meters.size(), 2):
		meters[i].style.display = display
	restart()

func cycle_follow() -> void:
	if meters.is_empty():
		return
	var count: int = stage.resource_counts().world_bindings
	var wanted := 250 if count == 500 else (0 if count == 250 else 500)
	for i in meters.size():
		var bind_here := wanted == 500 or (wanted == 250 and i % 2 == 0)
		if bind_here and not follows[i]:
			follows[i] = stage.follow_world(meters[i], anchors[i], camera)
		elif not bind_here and follows[i]:
			var slot = meters[i]
			var local: Vector2 = slot.parent.geometry.global_to_local(stage.viewport_to_design(camera.unproject_position(anchors[i].global_position)))
			follows[i].release()
			follows[i] = null
			slot.transform.position = local - slot.geometry.layout_rect.position
	restart()

func orbit(frame: int) -> void:
	camera.position.x = .05 * sin(frame * TAU / 120.0)

func resources() -> Dictionary:
	var data: Dictionary = stage.resource_counts()
	data.nodes = stage.page_root().query(UI.Element).size() + 1
	return data

func measure(label: String, change: Callable, ticket: int) -> Dictionary:
	var started := Time.get_ticks_usec()
	var warm := 0
	while Time.get_ticks_usec() - started < 1000000:
		change.call(warm)
		await get_tree().process_frame
		if ticket != serial:
			return {}
		warm += 1
	var warm_ms := (Time.get_ticks_usec() - started) / 1000.0
	var frames := []
	var start_x := Vector2.ZERO
	var min_x := Vector2(INF, INF)
	var max_x := Vector2(-INF, -INF)
	var previous := Time.get_ticks_usec()
	for n in 120:
		change.call(n)
		await get_tree().process_frame
		if ticket != serial:
			return {}
		var now := Time.get_ticks_usec()
		frames.append((now - previous) / 1000.0)
		previous = now
		if meters.size() >= 2:
			var xy := Vector2(meters[0].rect.position.x, meters[1].rect.position.x)
			if n == 0:
				start_x = xy
			min_x = min_x.min(xy)
			max_x = max_x.max(xy)
	var ordered := frames.duplicate()
	ordered.sort()
	var row := {"workload": label, "frames_ms": frames, "warmup_ms": warm_ms, "warmup_frames": warm,
		"p50": ordered[59], "p95": ordered[113], "p99": ordered[118], "max": ordered.back(), "active": resources()}
	if not meters.is_empty():
		row.first_pair_x = [start_x.x, start_x.y]
		row.travel_x = [max_x.x - min_x.x, max_x.y - min_x.y]
	return row

func restart() -> void:
	serial += 1
	var root = stage.page_root()
	var shown := meters.filter(func(meter): return meter.style.display != "none").size()
	var count: int = stage.resource_counts().world_bindings
	var label := "显示 %d / 跟随 %d" % [shown, count]
	root.find("meter-count").text = label
	root.find("meter-prev").text = "上次 · " + ("无" if last_timing == "" else last_timing)
	root.find("meter-time").text = "预热与采样中"
	comparison = {}
	var row := await measure(label, orbit, serial)
	if row.is_empty():
		return
	last_timing = "%s · 120 帧 · %.2f / %.2f / %.2f ms" % [label, row.p50, row.p95, row.p99]
	root.find("meter-time").text = last_timing
	row.visible = shown
	row.previous = root.find("meter-prev").text
	comparison = row

func start_profile() -> void:
	if busy:
		return
	busy = true
	profile = {}
	var before := resources()
	var results := []
	stage.page_root().find("profile-state").text = "正在测量 500 条血条"
	build_meters()
	var bars := await measure("500-bars", orbit, serial)
	if bars.is_empty():
		busy = false
		return
	results.append(bars)
	game.open("C03")
	var list = stage.page_root().find("spec-list")
	var inventory := await measure("C03", func(n): list.scroll_to_item((n * 67) % 10000, false), serial)
	if inventory.is_empty():
		busy = false
		return
	results.append(inventory)
	game.open("A04")
	var root = stage.page_root()
	root.find("plate").style.width = UI.Length.px(780)
	root.find("plate").style.height = UI.Length.px(280)
	var sample = root.find("sample")
	var filters := await measure("A04", func(n):
		if n % 30 == 0:
			sample.classes.toggle("variant"), serial)
	if filters.is_empty():
		busy = false
		return
	results.append(filters)
	game.open("E05")
	var ticket := serial
	for frame in 12:
		await get_tree().process_frame
		if ticket != serial:
			busy = false
			return
	var after := resources()
	profile = {"before": before, "after": after, "readings": results, "system": OS.get_name(),
		"gpu": RenderingServer.get_video_adapter_name(), "viewport": str(get_viewport().get_visible_rect().size)}
	_record_profile(before, after, results)
	show_profile()
	busy = false

func _record_profile(before: Dictionary, after: Dictionary, results: Array) -> void:
	var workouts := []
	var summary := []
	for row: Dictionary in results:
		workouts.append({
			"Workload": row.workload, "P50": row.p50, "P95": row.p95, "P99": row.p99, "Max": row.max,
			"Active": {"Nodes": row.active.nodes, "WorldBindings": row.active.world_bindings},
			"FramesMs": row.frames_ms,
		})
		summary.append({
			"Workload": row.workload, "P50": row.p50, "P95": row.p95, "P99": row.p99,
			"nodes": row.active.nodes, "world": row.active.world_bindings, "frames": row.frames_ms.size(),
		})
	var file := FileAccess.open("user://m2-profile.json", FileAccess.WRITE)
	if file != null:
		file.store_string(JSON.stringify({
			"System": profile.system, "Model": OS.get_model_name(), "GPU": profile.gpu,
			"Viewport": profile.viewport, "WarmupMs": 1000,
			"Before": {"Nodes": before.nodes, "WorldBindings": before.world_bindings},
			"Workloads": workouts,
			"After": {"Nodes": after.nodes, "WorldBindings": after.world_bindings},
		}))
		file.close()
	if OS.get_name() == "Android":
		for row: Dictionary in results:
			print("MUSEUM_PROFILE_TIMING ", JSON.stringify({
				"Workload": row.workload, "P50": row.p50, "P95": row.p95, "P99": row.p99, "Max": row.max,
				"Active": row.active,
			}))
			for offset in range(0, row.frames_ms.size(), 30):
				print("MUSEUM_PROFILE_SAMPLES ", JSON.stringify({
					"Workload": row.workload, "offset": offset,
					"samples": row.frames_ms.slice(offset, offset + 30),
				}))
	print("MUSEUM_PROFILE ", JSON.stringify({
		"before": before.nodes, "after": after.nodes, "remaining": after.world_bindings,
		"workloads": summary,
	}))

func show_profile() -> void:
	var root = stage.page_root()
	for i in profile.readings.size():
		var row: Dictionary = profile.readings[i]
		root.find(["bar-result", "list-result", "filter-result"][i]).text = "%s · %.2f / %.2f / %.2f ms · 节点 %d" % [
			row.workload, row.p50, row.p95, row.p99, row.active.nodes]
	root.find("profile-state").text = "%s · %s · 离页后节点 %d，世界绑定 %d" % [
		profile.system, profile.gpu, profile.after.nodes, profile.after.world_bindings]
