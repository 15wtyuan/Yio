extends Node

const UI := preload("res://addons/yio/nodes.gd")
@onready var stage := $Stage
var current := "home"
var count := 0
var changes := 0
var shader_a
var sampling := false
var coral := false
var hits := [0, 0]
var codes: Array = []
var all_codes: Array = []
var shown := ""
var card_index := 0
var mask_mode := 0
var submits := 0
var paused := 0
var resumed := 0
var world
var controls
var stages
var performance := preload("res://performance.gd").new()
var rows := []
var next_serial := 0
var host_keys := 0
var catalog_group := "all"
var catalog_query := ""
var catalog_scroll := Vector2.ZERO
const MASKS := ["none", "disc", "circle", "square"]

func _ready() -> void:
	add_child(performance)
	stage.register_component("museum-gauge", preload("res://gauge.gd"))
	stage.activated.connect(_activated)
	bind_page()

func open(page: String) -> void:
	if current == "home" and stage.page_root():
		catalog_scroll = stage.page_root().scroll_position
	if stage.load_page("res://yio/museum/%s.json" % page):
		shader_a = null
		if stages:
			stages.release()
			stages = null
		performance.leave()
		if is_instance_valid(world):
			world.queue_free()
			world = null
		current = page
		rows.clear()
		next_serial = 0
		count = 0
		changes = 0
		bind_page()

func bind_page() -> void:
	var root: UI.Element = stage.page_root()
	controls = null
	if current.left(1) in ["S", "P", "T", "A"] and ResourceLoader.exists("res://visual_pages.gd"):
		controls = load("res://visual_pages.gd").new(stage, current)
	if current == "home":
		bind_catalog(root)
	if current == "H01":
		stages = preload("res://stages.gd").new()
		add_child(stages)
		stages.bind(self)
	if current in ["E05", "E08"]:
		performance.bind(self, current)
	if current == "C03":
		controls = preload("res://inventory.gd").new()
		controls.bind(stage)
	if current in ["C04", "C05", "C06", "C07"]:
		controls = preload("res://components.gd").new()
		controls.bind(stage, current)
	if current in ["I03", "I04", "I05", "I06", "I08", "I10", "I11", "I12"]:
		controls = preload("res://controls.gd").new()
		controls.bind(stage, current)
	if current == "E07":
		stage.assets.atlas_idle_seconds = 0.8
		root.on_update(func(_delta):
			var resources = stage.resource_counts()
			var label = root.find("cache-reading")
			var value := "宿主驻留 %d 页 / 累计逐出 %d" % [resources.atlas_pages, resources.atlas_evictions]
			if label.text != value:
				label.text = value)
	if current == "I07":
		host_keys = 0
		root.key_event.connect(func(pressed: bool, code: int, _mods: int):
			if pressed and code == 109:
				changes += 1
				stage.set_text("ui-keys", str(changes)))
		(root.find("confirm") as UI.ActionButton).clicked.connect(func():
			submits += 1
			stage.set_text("decisions", str(submits)))
		submits = 0
		(root.find("background") as UI.ActionButton).clicked.connect(func():
			count += 1
			stage.set_text("clicks", str(count)))
	if current in ["H02", "H04"]:
		world = preload("res://world.gd").new()
		add_child(world)
		world.setup(stage, current)
	if current == "E04":
		refresh_device()
	if current == "I09":
		mask_mode = 0
		submits = 0
		var line := root.find("mask") as UI.TextField
		line.value_changed.connect(func(_value):
			changes += 1
			show_line())
		line.submitted.connect(func(value):
			submits += 1
			stage.set_text("last-submit", "已提交 " + value)
			show_line())
		var memo := root.find("memo") as UI.TextArea
		memo.value_changed.connect(func(value: String):
			stage.set_text("memo-reading", "多行长度 %d　换行 %d" % [value.to_utf16_buffer().size() / 2, value.count("\n")]))
	if current == "H03":
		sampling = false
		coral = false
		hits = [0, 0]
		bind_foil()
		var foil_b = stage.bind_canvas_shader(root.find("foil-b"), load("res://effects/foil.gdshader"))
		if foil_b:
			foil_b.material.set_shader_parameter("ink", Color("#e5af57"))
		else:
			push_error("H03: could not bind shader to foil-b")
	if current == "E06":
		all_codes = JSON.parse_string(FileAccess.get_file_as_string("res://diagnostic-codes.json"))
		var search := root.find("diagnostic-query") as UI.TextField
		search.value_changed.connect(filter_codes)
		shown = ""
		filter_codes("")
	if current == "C08":
		var items := ["mint", "gold", "coral"]
		for id: String in items:
			var item := root.find(id) as UI.ListItem
			item.clicked.connect(func():
				for other: String in items:
					root.find(other).set_class("picked", id == other)
				stage.set_text("picked-swatch", "当前色票 " + id))
	if current in ["L05", "L09"]:
		var rail := root.find("rail")
		rail.scrolled.connect(func(pos: Vector2, _delta: Vector2):
			stage.set_text("snap-offset", "%d px" % roundi(pos.y if current == "L09" else pos.x)))
		rail.page_changed.connect(func(index: int):
			changes += 1
			stage.set_text("snap-page", "第 %d / 3 页" % (index + 1))
			stage.set_text("snap-events", "结算 %d 次" % changes))

func _activated(id: String) -> void:
	var root: UI.Element = stage.page_root()
	if id.begins_with("open-"):
		open(id.trim_prefix("open-"))
	elif id == "reset":
		open(current)
	elif current == "H01":
		stages.action(id, false)
	elif is_instance_valid(world):
		world.action(id)
	elif current == "C02" and id in ["clone-row", "remove-row"]:
		if id == "clone-row":
			var row = root.get_template("blueprint").instantiate()
			if root.find("rack").add_child(row):
				next_serial += 1
				var number := str(next_serial)
				(row.find("serial") as UI.Text).text = number
				(row.find("pick") as UI.ActionButton).clicked.connect(func():
					row.set_class("selected", not row.has_class("selected"))
					count += 1
					stage.set_text("readout", "点击 %d · %s" % [count, number]))
				rows.append(row)
		elif not rows.is_empty():
			rows.pop_front().dispose()
		var numbers := PackedStringArray()
		for row in root.find("rack").query(".clone"):
			numbers.append(row.find("serial").text)
		stage.set_text("order", " · ".join(numbers) if not rows.is_empty() else "无实例")
	elif (id == "variant" or id.begins_with("toggle-")) and root.find("sample"):
		var name_to_toggle := id.trim_prefix("toggle-")
		var sample := root.find("sample")
		sample.set_class(name_to_toggle, not sample.has_class(name_to_toggle))
	elif id.begins_with("log-"):
		stage.set_text("readout", id.trim_prefix("log-"))
	elif id == "count":
		count += 1
		stage.set_text("readout", str(count))
	elif id in ["first-page", "next-page", "calibrate"]:
		var rail := root.find("rail")
		if id == "next-page":
			rail.scroll_to_page(rail.page_index + 1, true)
		else:
			rail.scroll_to_page(0, UI.ScrollBehavior.INSTANT)
			if id == "calibrate":
				rail.set_class("calibrated", not rail.has_class("calibrated"))
	elif id == "inspect-input":
		var line := root.find("limited") as UI.TextField
		var memo := root.find("sample") as UI.TextArea
		var locked := root.find("locked") as UI.TextField
		stage.set_text("input-reading", "单行长度 %d　手动换行 %d　只读值 %s" % [
			line.value.to_utf16_buffer().size() / 2, memo.value.count("\n"), locked.value])
	elif id.begins_with("mode-") and current == "L04":
		var mode := id.trim_prefix("mode-")
		if stage.set_adapt_mode(mode):
			stage.set_text("mode-reading", mode)
	elif current == "H03":
		match id:
			"shader-tint":
				coral = not coral
				bind_foil()
			"shader-source":
				sampling = not sampling
				bind_foil()
			"shader-release":
				if shader_a:
					shader_a.release()
				shader_a = null
				coral = false
				sampling = false
			"shader-hit-a", "shader-hit-b":
				hits[int(id.ends_with("b"))] += 1
				stage.set_text("shader-hits", "A %d  /  B %d" % hits)
	elif current == "E04" and id in ["device-mark", "device-refresh"]:
		if id == "device-mark":
			count += 1
		refresh_device()
	elif current == "I09":
		var line := root.find("mask") as UI.TextField
		match id:
			"change-mask":
				line.set_class(MASKS[mask_mode], false)
				mask_mode = (mask_mode + 1) % MASKS.size()
				line.set_class(MASKS[mask_mode], true)
				show_line()
			"select-middle":
				line.focus()
				line.selection = Vector2i(line.value.left(1).to_utf8_buffer().size(), line.value.left(3).to_utf8_buffer().size())
			"restore-line":
				line.value = "12345678"
				line.focus()
				show_line()
			"inspect-editors":
				stage.set_text("locks-reading", "%s / %s / %s" % [
					root.find("readonly-note").value, root.find("disabled-note").value, root.find("disabled-line").value])
	elif current == "E07" and id in ["first-a", "second-a", "only-b"]:
		var image := root.find("image-" + id)
		image.set_class("off", not image.has_class("off"))
		var a := int(not root.find("image-first-a").has_class("off")) + int(not root.find("image-second-a").has_class("off"))
		stage.set_text("visible-sprites", "A 可见 %d / B 可见 %d" % [a, int(not root.find("image-only-b").has_class("off"))])
	elif current == "E06" and not codes.is_empty() and id in ["next-code", "previous-code"]:
		card_index = posmod(card_index + (1 if id == "next-code" else -1), codes.size())
		show_card()

func bind_catalog(root) -> void:
	var search = root.find("search")
	var entries := []
	for row in root.query(".entry"):
		var id: String = row.id.trim_prefix("open-")
		entries.append([row, id.left(1), row.find("terms-" + id).text])
	var families = root.query(".family")
	var filters = root.query(".filter")
	var refresh := func():
		var visible := {}
		var matches := 0
		for entry in entries:
			var show: bool = (catalog_group == "all" or entry[1] == catalog_group) and (catalog_query.is_empty() or entry[2].containsn(catalog_query.strip_edges()))
			entry[0].style.display = "flex" if show else "none"
			if show:
				visible[entry[1]] = true
				matches += 1
		for family in families:
			family.style.display = "flex" if visible.has(family.id.trim_prefix("family-")) else "none"
		for tab in filters:
			tab.set_class("chosen", tab.id == "group-" + catalog_group)
		root.find("matches").text = "%d 项" % matches if matches else "无匹配标本"
	search.value = catalog_query
	search.value_changed.connect(func(value):
		catalog_query = value
		refresh.call())
	for tab in filters:
		tab.clicked.connect(func():
			catalog_group = tab.id.trim_prefix("group-")
			refresh.call())
	refresh.call()
	if catalog_scroll.y > 0:
		stage.call_after_layout(func(): root.scroll_to(catalog_scroll, UI.ScrollBehavior.INSTANT))

func bind_foil() -> void:
	var texture = load("res://effects/source-texture.tres") if sampling else null
	var binding = stage.bind_canvas_shader(stage.page_root().find("foil-a"), load("res://effects/foil.gdshader"), texture)
	if not binding:
		push_error("H03: could not bind shader to foil-a")
		return
	shader_a = binding
	shader_a.material.set_shader_parameter("sample_source", sampling)
	shader_a.material.set_shader_parameter("ink", Color("#e3836e" if coral else "#80b6a0"))

func _unhandled_key_input(event: InputEvent) -> void:
	if current == "I07" and event is InputEventKey and event.keycode == KEY_M and event.pressed and not event.echo:
		host_keys += 1
		stage.set_text("host-keys", str(host_keys))

func _input(event: InputEvent) -> void:
	if current == "I08" and controls and event is InputEventMouseMotion:
		controls.cursor_position = stage.viewport_to_design(event.position)

func show_line() -> void:
	stage.set_text("line-reading", "%s　原文 %s　变化 %d　提交 %d" % [
		MASKS[mask_mode], stage.page_root().find("mask").value, changes, submits])

func _notification(what: int) -> void:
	if what == NOTIFICATION_APPLICATION_PAUSED:
		paused += 1
	elif what == NOTIFICATION_APPLICATION_RESUMED:
		resumed += 1
	else:
		return
	if current == "E04" and is_instance_valid(stage):
		refresh_device()

func refresh_device() -> void:
	var package: String = stage.assets.root.path_join("ui/museum.pkg.bin")
	var sha := FileAccess.get_sha256(package)
	var package_format := 0
	var file := FileAccess.open(package, FileAccess.READ)
	if file != null and file.get_length() >= 8 and file.get_buffer(4) == "YPKG".to_utf8_buffer():
		package_format = file.get_32()
	var platform := OS.get_name()
	var arch := Engine.get_architecture_name()
	var abi := "arm64-v8a" if platform == "Android" and arch == "arm64" else arch
	var engine: String = Engine.get_version_info().string
	var size_: Vector2 = get_viewport().get_visible_rect().size
	var safe: Rect2 = stage.safe_viewport_rect
	stage.set_text("device-package", "SHA-256 " + sha)
	stage.set_text("device-platform", "%s %s · %s" % [platform, OS.get_version(), abi])
	stage.set_text("device-host", "Godot " + engine)
	stage.set_text("device-window", "%d × %d · (%d, %d) %d × %d" % [
		roundi(size_.x), roundi(size_.y), roundi(safe.position.x), roundi(safe.position.y),
		roundi(safe.size.x), roundi(safe.size.y)])
	stage.set_text("device-life", "退后台 %d  /  恢复 %d  /  标记 %d" % [paused, resumed, count])
	print("MUSEUM_DEVICE ", JSON.stringify({
		"platform": platform, "abi": abi, "engine": engine, "packageFormat": package_format,
		"packageSha256": sha, "marker": count, "backgroundCount": paused, "resumeCount": resumed,
		"viewport": [roundi(size_.x), roundi(size_.y)],
		"safeRect": [roundi(safe.position.x), roundi(safe.position.y), roundi(safe.size.x), roundi(safe.size.y)],
	}))

func filter_codes(query: String) -> void:
	var pattern := query.strip_edges()
	codes = all_codes.filter(func(code: String): return pattern.is_empty() or code.containsn(pattern))
	card_index = 0
	show_card()

func show_card() -> void:
	if shown != "":
		stage.set_class("case-" + shown, "shown", false)
	shown = "" if codes.is_empty() else codes[card_index]
	if shown == "":
		stage.set_text("position", "没有匹配的诊断码")
	else:
		stage.set_class("case-" + shown, "shown", true)
		stage.set_text("position", "%d / %d · %s" % [card_index + 1, codes.size(), shown])
