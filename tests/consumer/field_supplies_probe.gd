extends Node

const UI := preload("res://addons/yio/nodes.gd")
const ApiProbe := preload("res://gdscript_api_probe.gd")
var slots: Dictionary[UI.ListItem, int] = {}
var reuse := 0
var releases := 0
var retired_binds := 0
var changes: Array[float] = []
var errors: Array[String] = []

func _ready() -> void:
	get_window().content_scale_size = Vector2i(800, 480)
	get_window().content_scale_mode = Window.CONTENT_SCALE_MODE_CANVAS_ITEMS
	run.call_deferred()

func frames(count := 3) -> void:
	for i in count:
		await get_tree().process_frame

func check(ok: bool, description: String) -> void:
	if not ok:
		errors.append(description)
		push_error(description)

func mouse(point: Vector2, button: MouseButton, factor := 1.0) -> void:
	var motion := InputEventMouseMotion.new()
	motion.position = point
	get_viewport().push_input(motion, true)
	for pressed: bool in [true, false]:
		var event := InputEventMouseButton.new()
		event.position = point
		event.button_index = button
		event.button_mask = MOUSE_BUTTON_MASK_LEFT if pressed and button == MOUSE_BUTTON_LEFT else 0
		event.pressed = pressed
		event.factor = factor
		get_viewport().push_input(event, true)

func click(element: UI.Element) -> void:
	mouse(element.rect.get_center(), MOUSE_BUTTON_LEFT)

func key(code: Key, unicode := 0) -> void:
	for pressed: bool in [true, false]:
		var event := InputEventKey.new()
		event.keycode = code
		event.unicode = unicode if pressed else 0
		event.pressed = pressed
		get_viewport().push_input(event)

func bound(row: UI.ListItem, index: int) -> void:
	if slots.has(row) and slots[row] != index:
		reuse += 1
	slots[row] = index

func read(panel: UI.Element, id: String) -> String:
	return (panel.find(id) as UI.Text).text

func manifest_row(rows: Array[UI.ListItem]) -> UI.ListItem:
	for row in rows:
		if row.index == 0:
			return row
	return null

func check_manifest(stage: Control) -> void:
	var manifest: UI.Element = stage.page_root().find("ridge").mount("dispatch")
	var stamp := manifest.find("stamp") as UI.Text
	var capture := OS.get_cmdline_user_args()
	if capture.is_empty():
		await frames()
	else:
		await RenderingServer.frame_post_draw
		save_stamp(stamp, capture[0].path_join("first.png"))
		stamp.text = stamp.text
		await RenderingServer.frame_post_draw
		save_stamp(stamp, capture[0].path_join("rewritten.png"))

	var rows: Array[UI.ListItem] = []
	var hits: Array[String] = []
	var list := manifest.find("orders") as UI.ListView
	var records: Array[String] = ["Day 1 / Rations"]
	list.bind_item.connect(func(row: UI.ListItem, index: int):
		rows.append(row)
		(row.find("label") as UI.Text).text = records[index])
	list.set_item_count(1)
	await frames()
	var row := manifest_row(rows)
	check(row != null, "bound first manifest order")
	if not row:
		return
	records[0] = "Updated / Rations"
	check(list.refresh_item(0), "refresh visible list item")
	await frames()
	check((row.find("label") as UI.Text).text == records[0], "refresh rebinds row data")
	records.insert(1, "Day 1 / Lamp oil")
	check(list.notify_inserted(1) and list.item_count == 2, "notify inserted updates virtual count")
	await frames()
	records.reverse()
	check(list.notify_moved(1, 0), "notify moved updates slot indices")
	await frames()
	records.remove_at(1)
	check(list.notify_removed(1) and list.item_count == 1, "notify removed updates virtual count")
	await frames()
	row = manifest_row(rows)
	check(row != null and read(row, "label") == records[0], "click the slot currently bound to the moved order")
	if not row:
		return
	var label := row.find("label")
	var details := row.find("details") as UI.ActionButton
	row.clicked.connect(func(): hits.append("row %d" % row.index))
	details.clicked.connect(func(): hits.append("details %d" % row.index))
	var activated := func(id: String):
		if id == "details": hits.append("activated")
	stage.activated.connect(activated)
	click(label)
	click(details)
	await frames()
	check(hits == ["row 0", "details 0", "activated"], "live row and inner button each receive their hit: %s" % [hits])
	hits.clear()
	var clear := manifest.find("clear") as UI.ActionButton
	clear.clicked.connect(func(): list.set_item_count(0))
	click(clear)
	click(label)
	click(details)
	await frames()
	check(row.is_live() and row.index == -1 and hits.is_empty(), "suppress queued row and inner-button hits after clear: %s" % [hits])
	hits.clear()
	list.set_item_count(1)
	await frames()
	var rebound := manifest_row(rows)
	if rebound:
		var rebound_details := rebound.find("details") as UI.ActionButton
		if rebound_details != details:
			rebound_details.clicked.connect(func(): hits.append("details %d" % rebound.index))
		rebound_details.clicked.connect(func(): list.set_item_count(0), CONNECT_ONE_SHOT)
		click(rebound_details)
	await frames()
	check(hits == ["details 0"], "recheck binding between clicked and activated: %s" % [hits])
	stage.activated.disconnect(activated)
	manifest.unmount()

func save_stamp(stamp: UI.Text, path: String) -> void:
	var image := get_viewport().get_texture().get_image().get_region(Rect2i(stamp.rect))
	check(image.save_png(path) == OK, "capture mounted stamp")

func run() -> void:
	await frames()
	var game = get_tree().current_scene
	var stage = game.get_node("Stage")
	var first_page: UI.Element = stage.page_root()
	game.reopen()
	var ridge := game.panels.ridge as UI.YioContainer
	var marsh := game.panels.marsh as UI.YioContainer
	var list := ridge.find("orders") as UI.ListView
	list.bind_item.connect(bound)
	await frames(8)
	check(not first_page.is_live() and stage.page_root().find("issue") == null, "page and instance scopes")
	var title := ridge.find("title") as UI.Text
	var depot_index := ridge.get_child_index(title)
	check(title.parent == ridge and ridge.child_count == ridge.children.size(), "typed parent and child enumeration")
	var classes := title.classes
	check(classes.add("probe-state") and classes.contains("probe-state"), "class list adds and reads")
	check(classes.replace("probe-state", "probe-ready") and classes.contains("probe-ready"), "class list replaces")
	check(classes.toggle("probe-ready") and not classes.contains("probe-ready"), "class list toggles")
	check(ridge.remove_child(title) and title.is_live() and title.parent == null, "remove from parent preserves node handle")
	check(ridge.insert_child(title, depot_index) and title.parent == ridge and ridge.get_child_index(title) == depot_index, "reattach preserves child position")
	var issue := ridge.find("issue") as UI.ActionButton
	check(issue == ridge.find("issue") and issue != marsh.find("issue"), "stable per-instance wrapper")
	var update_ticks: Array[int] = []
	var update_subscription := issue.on_update(func(_delta: float): update_ticks.append(1))
	await frames(3)
	check(not update_ticks.is_empty(), "per-node update subscription runs")
	click(issue)
	await frames()
	check(read(ridge, "stock") == "40 in store" and read(marsh, "stock") == "30 in store", "ridge issue once")
	click(marsh.find("issue"))
	await frames()
	check(read(marsh, "stock") == "27 in store" and read(ridge, "stock") == "40 in store", "marsh issue once")

	var quantity := ridge.find("quantity") as UI.NumberField
	quantity.value_changed.connect(func(value: float): changes.append(value))
	quantity.value = 4
	click(quantity)
	await frames()
	key(KEY_UP)
	await frames()
	check(quantity.value == 5 and changes == [5.0], "numeric edit signal")
	click(issue)
	await frames()
	check(read(ridge, "stock") == "35 in store", "edited issue quantity")

	var pane := ridge.find("pane")
	mouse(pane.rect.get_center(), MOUSE_BUTTON_WHEEL_DOWN, 4.0)
	await frames(40)
	var scrolled := read(ridge, "scroll")
	check(reuse > 0 and scrolled == "Scroll 400", "scroll and reuse")
	check(read(marsh, "scroll") == "Scroll 0", "independent scroll")
	var picked := ""
	for row: UI.ListItem in slots:
		if row.index == 13 and pane.rect.has_point(row.rect.get_center()):
			picked = game.depots.ridge.orders[row.index]
			check(read(row, "label") == picked, "rebound label")
			check(row.clicked.get_connections().size() == 1, "single row subscription")
			click(row)
			break
	await frames()
	check(picked == "Day 5 / Lamp oil" and read(ridge, "selection") == picked, "pick current slot record")
	list.set_item_count(0)
	await frames()
	for row: UI.ListItem in slots:
		check(row.index == -1, "parked slot has no record")

	var retained := ridge.find("stock") as UI.Text
	issue.released.connect(func(): releases += 1)
	click(ridge.find("replace"))
	click(issue) # Both hits belong to the old instance in the same Rust frame.
	await frames()
	check(not ridge.is_live() and not retained.is_live() and releases == 1 and not update_subscription._active, "synchronous subtree release and callback retirement")
	check(issue.clicked.get_connections().is_empty() and not ridge.unmount(), "idempotent cleanup")
	for row: UI.ListItem in slots:
		check(not row.is_live() and row.index == -1, "unmounted slot")
	ridge = game.panels.ridge
	retained.text = "stale"
	check(read(ridge, "stock") == "35 in store" and marsh.is_live(), "queued old click dropped")
	click(ridge.find("issue"))
	await frames()
	check(read(ridge, "stock") == "30 in store", "replacement subscribed once")
	game.reopen()
	await frames()
	check(not ridge.is_live() and not marsh.is_live(), "reopen retires both instances")
	ridge = game.panels.ridge
	check(read(ridge, "stock") == "30 in store", "game inventory survives reopen")
	var retired_list := ridge.find("orders") as UI.ListView
	retired_list.set_item_count(0)
	await frames()
	retired_list.bind_item.connect(func(_row: UI.ListItem, _index: int):
		retired_binds += 1
		game.reopen())
	retired_list.set_item_count(12)
	await frames()
	check(retired_binds == 1 and not retired_list.is_live(), "reopen inside first bind drops old batch")
	ridge = game.panels.ridge
	stage.close_page()
	check(not ridge.is_live() and stage.page_root() == null, "explicit close")
	game.reopen()
	game.panels.ridge.unmount()
	await check_manifest(stage)
	var api_probe := ApiProbe.new(self)
	await api_probe.run(stage, game.depots.ridge.stock)
	var last: UI.Element = stage.page_root()
	stage.queue_free()
	await frames()
	check(not last.is_live() and last.find("ridge") == null, "stage destruction")
	print("YIO_SUPPLIES ", JSON.stringify({"stocks": [game.depots.ridge.stock, game.depots.marsh.stock],
		"edits": changes, "selection": picked, "scroll": scrolled, "reused_binds": reuse,
		"retired_issue": releases, "binds_before_reopen": retired_binds, "api": api_probe.readings, "errors": errors}))
	get_tree().quit(0 if errors.is_empty() else 1)
