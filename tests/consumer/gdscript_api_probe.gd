extends RefCounted

const UI := preload("res://addons/yio/nodes.gd")
const Stage := preload("res://addons/yio/stage.gd")
const CAMP := "res://yio/expedition/camp.json"

class SupplyCard extends UI.CustomElement:
	pass

var _probe: Node
var readings: Dictionary = {}

func _init(probe: Node) -> void:
	_probe = probe

func check(ok: bool, description: String) -> void:
	_probe.check(ok, description)

func run(stage: Stage, stock: int) -> void:
	check_mapping()
	check(stage.register_component("supply-card", SupplyCard), "register a custom host wrapper")
	var dock := stage.page_root().find("ridge") as UI.YioContainer
	var panel := dock.mount("api-review") as UI.YioContainer
	check(panel != null and panel.parent == dock, "mounted component root is a container")
	if not panel:
		return
	var card := panel.find("sample-card") as SupplyCard
	check(card != null and card.tag == "supply-card" and card.child_count > 0, "custom element dispatch")
	if card:
		# The HTML compiler replaces <slot> with its projected or fallback children.
		var component := card.child_at(0) as UI.YioContainer
		check(component != null and component.child_at(0) is UI.Text, "mounted slot fallback is accessible through its component")

	check_queries(panel)
	await check_container_scope(stage)
	check_ranges(panel)
	check_tree(panel)
	await check_updates(stage, panel)
	await check_click_cancellation(stage, panel)
	await check_dialog_cancellation(stage, panel)
	await check_focus(panel)
	await check_scroll(panel)
	await check_styles(stage, panel, stock)
	await check_animation(panel)
	await check_layout_and_stage(stage, panel)
	await check_package(stage, panel)
	await check_templates(panel)
	await check_tween(panel)
	panel.unmount()

func check_mapping() -> void:
	var source := FileAccess.open("res://api_mapping.tsv", FileAccess.READ)
	check(source != null, "installed API mapping is readable")
	if not source:
		return
	source.get_csv_line("\t")
	var counts := {"api-type": 0, "api-member": 0, "event": 0}
	var checked := 0
	while not source.eof_reached():
		var row := source.get_csv_line("\t")
		if row.size() != 6:
			check(row == PackedStringArray([""]), "mapping row has six columns")
			continue
		counts[row[1]] += 1
		if row[4] == "sdk-rejected":
			check(row[2] == "ListView.Children" and row[3].is_empty(), "only the SDK's unsupported enumeration lacks a callable")
			continue
		for target in row[3].split(" / "):
			var kind: String = "signal" if row[1] == "event" or row[4] == "signal-adapted" else row[1]
			check(mapped_target_exists(target, kind), "mapping declares a callable owner for %s at %s" % [row[2], target])
		checked += 1
	check(counts == {"api-type": 40, "api-member": 245, "event": 30}, "mapping covers the M2 registry")
	readings.mapped_entries_checked = checked

func mapped_target_exists(path: String, kind: String) -> bool:
	var segments := path.split(".")
	var script: Script
	match segments[0]:
		"UI": script = UI
		"Stage": script = Stage
		_: return false
	var owner_end := segments.size() if kind == "api-type" else segments.size() - 1
	for index in range(1, owner_end):
		script = script.get_script_constant_map().get(segments[index]) as Script
		if script == null:
			return false
	if kind == "api-type":
		return true
	var name := segments[-1]
	while script:
		var members := script.get_script_signal_list()
		if kind != "signal":
			members.append_array(script.get_script_method_list())
			members.append_array(script.get_script_property_list())
		for member in members:
			if member.name == name:
				return true
		script = script.get_base_script()
	return false

func check_container_scope(stage: Stage) -> void:
	var stages: Array[Stage] = []
	var rows: Array[UI.ListItem] = []
	for index in 2:
		var other := Stage.new()
		other.page_path = ""
		other.size = stage.size
		other.hide()
		stage.get_parent().add_child(other)
		stages.append(other)
		check(other.load_page(CAMP), "load independent stage " + str(index))
		var manifest := other.page_root().find("ridge").mount("dispatch") as UI.YioContainer
		var list := manifest.find("orders") as UI.ListView
		var order: String = ["Day 1 / Rations", "Day 1 / Water"][index]
		list.bind_item.connect(func(row: UI.ListItem, _item_index: int):
			(row.find("label") as UI.Text).text = order
			rows.append(row), CONNECT_ONE_SHOT)
		list.item_count = 1
		check(list.child_count == 1, "list child count uses logical items")
	await _probe.frames()
	check(rows.size() == 2, "both stages bound a virtual row")
	if rows.size() == 2:
		var first := rows[0]
		var second := rows[1]
		var label := first.find("label") as UI.Text
		var other_label := second.find("label") as UI.Text
		var detail := first.find("details") as UI.ActionButton
		var original := first.children
		var other_original := second.children
		check(label._handle == other_label._handle, "both independent stage fixtures reuse the same numeric handles")
		check(first.get_child_index(other_label) == -1 and not first.remove_child(other_label), "foreign child lookup and removal rejected")
		check(not first.set_child_index(other_label, 1) and not first.swap_children(detail, other_label), "foreign child movement and swap rejected")
		check(first.remove_child(label), "detach local child")
		check(not first.add_child(other_label) and not first.insert_child(other_label, 0) and label.parent == null, "foreign attach and insert rejected even when the local key is detached")
		check(first.insert_child(label, 0) and first.children == original and second.children == other_original, "both page trees and their wrappers retain their own children")
		check(first.set_child_index(label, 1) and first.child_at(1) == label, "move first to last")
		check(first.set_child_index(label, 0) and first.child_at(0) == label, "move last to first")
		check(first.swap_children_at(0, 1) and first.children == [detail, label], "swap distinct siblings in place")
		check(first.swap_children(detail, detail) and first.set_child_index(detail, 0), "same-position operations succeed")
		check(first.swap_children(detail, label) and first.children == original, "swap back without replacing wrappers")
		check(second.children == other_original and label.text != other_label.text, "peer row order and game data unchanged")
		readings.cross_stage = [label.text, other_label.text]
	for other in stages:
		other.queue_free()

func check_queries(panel: UI.YioContainer) -> void:
	var layout := panel.find("review-layout")
	var number := panel.find("review-number")
	var slider := panel.find("review-slider")
	var progress := panel.find("review-progress")
	var containers := panel.query("div.review-value")
	var values := panel.query(".review-value")
	check(containers == [layout] and layout is UI.YioContainer, "div selector matches the M2 Container kind")
	check(values == [layout, number, slider, progress], "class selector keeps matching controls in document order")
	check(panel.query("progress.review-value") == [progress], "progress selector matches its kind when authored as a div")
	check(panel.query(UI.NumberField) == [number] and panel.query("spinbutton.review-value").is_empty(), "wrapper query selects role-derived controls")
	check(panel.query("div.") == panel.query("div") and panel.query(".").is_empty(), "M2 selector handles an empty class suffix")
	readings.query_div = []
	for node in containers:
		readings.query_div.append(node.id)
	var thumbs := panel.query("div.review-thumb")
	var fills := panel.query(".review-fill")
	var slider_children := slider.query("div.review-thumb")
	var progress_children := progress.query(UI.YioContainer)
	check(thumbs == [layout.find("layout-thumb")] and fills == [layout.find("layout-fill")], "selector reaches public container children and skips internal control parts")
	check(slider_children.is_empty() and progress_children.is_empty(), "query starting on a non-container has no descendants")
	var typed := panel.query(UI.YioContainer)
	check(not typed.has(slider.find("slider-thumb")) and not typed.has(progress.find("progress-fill")), "typed traversal stops at the same leaf controls")
	check(layout.find("layout-label").query(UI.Text).size() == 1, "M2 TextElement can query its text child")
	readings.query_children = [thumbs.size(), fills.size(), slider_children.size(), progress_children.size()]

func check_ranges(panel: UI.YioContainer) -> void:
	var number := panel.find("review-number") as UI.NumberField
	var slider := panel.find("review-slider") as UI.YioSlider
	var progress := panel.find("review-progress") as UI.YioProgressBar
	number.max_value = 10
	slider.max_value = 10
	progress.max_value = 10
	check(number.value == 10 and slider.value == 10 and progress.value == 10, "max changes constrain all three controls")
	number.value = 1
	slider.value = 1
	progress.value = 1
	number.min_value = 7
	slider.min_value = 7
	progress.min_value = 7
	check(number.value == 7 and slider.value == 7 and progress.value == 7, "min changes constrain all three controls")
	number.max_value = 100
	slider.max_value = 100
	number.step = 3
	slider.step = 3
	check(number.value == 7 and slider.value == 7, "step change keeps the current value")
	number.value = 11
	slider.value = 11
	check(number.value == 10 and slider.value == 10, "new values follow the updated step")
	number.step = -1
	slider.step = NAN
	check(number.step == 3 and slider.step == 3, "invalid step leaves the control alone")
	readings.ranges = [number.value, slider.value, progress.value]

func check_tree(panel: UI.YioContainer) -> void:
	var tree := panel.find("review-tree") as UI.YioTree
	var other := panel.find("other-tree") as UI.YioTree
	var first := tree.find("first-supply") as UI.YioTreeItem
	var second := tree.find("second-supply") as UI.YioTreeItem
	var unrelated := other.find("other-supply") as UI.YioTreeItem
	var other_before := other.selected_item
	var signals: Array[UI.YioTreeItem] = []
	tree.selection_changed.connect(func(item: UI.YioTreeItem): signals.append(item))
	first.select()
	check(tree.selected_item == first and first.selected, "select tree item from its wrapper")
	tree.selected_item = second
	check(tree.selected_item == second and second.selected and not first.selected, "assign a new selection to the owning tree")
	tree.selected_item = unrelated
	check(tree.selected_item == second and other.selected_item == other_before, "reject a selection from another tree")
	tree.selected_item = null
	check(tree.selected_item == null and not second.selected and signals.is_empty(), "clear tree selection without a user signal")
	readings.tree_programmatic_signals = signals.size()

func check_updates(stage: Stage, panel: UI.YioContainer) -> void:
	var first := panel.find("review-issue") as UI.ActionButton
	first.focus()
	await _probe.frames()
	var frames_seen: Array[int] = []
	var deltas: Array[float] = []
	var subscription := first.on_update(func(delta: float):
		frames_seen.append(Engine.get_process_frames())
		deltas.append(delta)
		if frames_seen.size() <= 4:
			stage.set_adapt_mode("letterbox"))
	await _probe.frames(5)
	var distinct: Dictionary = {}
	for frame in frames_seen:
		distinct[frame] = true
	check(frames_seen.size() >= 4 and distinct.size() == frames_seen.size() and not deltas.has(0.0), "update fires once per process frame during synchronous layout")
	var delivered := frames_seen.size()
	_probe.key(KEY_RIGHT)
	check(frames_seen.size() == delivered, "keyboard layout sync does not dispatch another update in this frame")
	subscription.dispose()
	await _probe.frames(2)
	check(frames_seen.size() == delivered, "disposed update subscription cannot run again")
	readings.update_frames = delivered

func mouse_edge(element: UI.Element, pressed: bool) -> void:
	mouse_edge_at(element.rect.get_center(), pressed)

func mouse_edge_at(point: Vector2, pressed: bool) -> void:
	var event := InputEventMouseButton.new()
	event.position = point
	event.button_index = MOUSE_BUTTON_LEFT
	event.button_mask = MOUSE_BUTTON_MASK_LEFT if pressed else 0
	event.pressed = pressed
	_probe.get_viewport().push_input(event, true)

func check_click_cancellation(stage: Stage, panel: UI.YioContainer) -> void:
	var issue := panel.find("review-issue") as UI.ActionButton
	var log: Array[String] = []
	issue.click.connect(func(_p: Vector2, _contact: int, _button: int): log.append("click"))
	issue.clicked.connect(func(): log.append("clicked"))
	var activated := func(id: String):
		if id == "review-issue":
			log.append("activated")
	stage.activated.connect(activated)
	var cancel := func(_p: Vector2, contact: int, _button: int):
		log.append("down")
		issue.cancel_click(contact)
		stage.set_adapt_mode("letterbox")
	issue.down.connect(cancel)
	mouse_edge(issue, true)
	mouse_edge(issue, false)
	await _probe.frames()
	mouse_edge(issue, true)
	await _probe.frames()
	mouse_edge(issue, false)
	await _probe.frames()
	check(log == ["down", "down"], "down cancels click, clicked and activated for same and split batches")
	issue.down.disconnect(cancel)
	log.clear()
	issue.down.connect(cancel, CONNECT_ONE_SHOT)
	mouse_edge(issue, true)
	mouse_edge(issue, false)
	mouse_edge(issue, true)
	mouse_edge(issue, false)
	await _probe.frames()
	check(log == ["down", "click", "clicked", "activated"], "cancelled press does not consume the next click on the same contact")
	stage.activated.disconnect(activated)
	readings.click = log.duplicate()

func click_edges(element: UI.Element, split_frames: bool) -> void:
	var point := element.rect.get_center()
	mouse_edge_at(point, true)
	if split_frames:
		await _probe.frames()
	mouse_edge_at(point, false)
	await _probe.frames()

func check_dialog_cancellation(stage: Stage, panel: UI.YioContainer) -> void:
	var opener := panel.find("review-dialog-open") as UI.ActionButton
	var closer := panel.find("review-dialog-close") as UI.ActionButton
	var background := panel.find("review-replace") as UI.ActionButton
	var runtime: RefCounted = panel._api().runtime
	var clicked: Array[String] = []
	var activated: Array[String] = []
	var background_hits: Array[String] = []
	opener.clicked.connect(func(): clicked.append("open"))
	closer.clicked.connect(func(): clicked.append("close"))
	background.clicked.connect(func(): background_hits.append("change watch"))
	var activation := func(id: String):
		if id.begins_with("review-dialog-"):
			activated.append(id.trim_prefix("review-dialog-"))
	stage.activated.connect(activation)
	var modal_states: Array[bool] = []
	for split: bool in [false, true]:
		var timing := "split frames" if split else "same frame"
		clicked.clear()
		activated.clear()
		opener.down.connect(func(_p: Vector2, contact: int, _button: int):
			stage.set_adapt_mode("letterbox")
			opener.cancel_click(contact), CONNECT_ONE_SHOT)
		await click_edges(opener, split)
		modal_states.append(runtime.has_modal())
		check(not runtime.has_modal() and clicked.is_empty() and activated.is_empty(), "%s cancel suppresses dialog opening and both signals" % timing)
		if not runtime.has_modal():
			if split:
				await click_edges(opener, true)
			else:
				_probe.click(opener)
				_probe.click(background)
				await _probe.frames()
		modal_states.append(runtime.has_modal())
		check(runtime.has_modal() and clicked == ["open"] and activated == ["open"], "%s normal click opens the dialog once" % timing)
		closer.down.connect(func(_p: Vector2, contact: int, _button: int):
			closer.cancel_click(contact), CONNECT_ONE_SHOT)
		await click_edges(closer, split)
		modal_states.append(runtime.has_modal())
		check(runtime.has_modal() and clicked == ["open"] and activated == ["open"], "%s cancel suppresses dialog closing and both signals" % timing)
		if runtime.has_modal():
			await click_edges(closer, split)
		modal_states.append(runtime.has_modal())
		check(not runtime.has_modal() and clicked == ["open", "close"] and activated == ["open", "close"], "%s normal click closes the dialog once" % timing)
	check(background_hits.is_empty(), "allowed modal opening takes effect before a queued background click")
	var disabled_open: Array[Array] = []
	for split: bool in [false, true]:
		clicked.clear()
		activated.clear()
		opener.down.connect(func(_p: Vector2, _contact: int, _button: int):
			opener.disabled = true, CONNECT_ONE_SHOT)
		await click_edges(opener, split)
		var observed := [opener.disabled, runtime.has_modal(), clicked.size(), activated.size()]
		disabled_open.append(observed)
		check(observed == [true, false, 0, 0], "disabling the opener in down vetoes the dialog and signals (split frames: %s)" % split)
		opener.disabled = false
		if runtime.has_modal():
			await click_edges(closer, split)
		clicked.clear()
		activated.clear()
		await click_edges(opener, split)
		check(runtime.has_modal() and clicked == ["open"] and activated == ["open"], "re-enabled opener works on the next press")
		await click_edges(closer, split)

		var parent := opener.parent as UI.YioContainer
		var index := parent.get_child_index(opener)
		clicked.clear()
		activated.clear()
		opener.down.connect(func(_p: Vector2, _contact: int, _button: int):
			opener.remove_from_parent(), CONNECT_ONE_SHOT)
		await click_edges(opener, split)
		check(opener.is_live() and opener.parent == null, "detached opener remains available for reuse")
		check(not runtime.has_modal() and clicked.is_empty() and activated.is_empty(), "detached opener cannot act on release (split frames: %s)" % split)
		check(parent.insert_child(opener, index), "reattach the original opener")
		await _probe.frames()
		await click_edges(opener, split)
		await click_edges(closer, split)
		check(not runtime.has_modal() and clicked == ["open", "close"] and activated == ["open", "close"], "reattached opener and closer each deliver one new click")
	stage.activated.disconnect(activation)
	readings.dialog_modals = modal_states
	readings.disabled_dialog_open = disabled_open

func check_focus(panel: UI.YioContainer) -> void:
	var first := panel.find("review-issue") as UI.ActionButton
	var second := panel.find("review-replace") as UI.ActionButton
	var removed := panel.find("review-remove") as UI.ActionButton
	var log: Array[String] = []
	var routed: Array[String] = []
	panel.on(&"focus_in", func(event: UI.RoutedEvent):
		if event.target == first and event.current_target == panel:
			routed.append("capture"), true)
	first.on(&"focus_in", func(_event: UI.RoutedEvent): routed.append("target"), false, true)
	var parent_hook := panel.on(&"focus_in", func(event: UI.RoutedEvent):
		if event.target == first:
			routed.append("bubble"))
	first.focus_in.connect(func(): log.append("first in"))
	first.focus_out.connect(func(): log.append("first out"))
	second.focus_in.connect(func(): log.append("second in"))
	panel.focus_in.connect(func(): log.append("parent in"))
	panel.focus_out.connect(func(): log.append("parent out"))
	# The preceding pointer test may have left the first button focused.
	second.focus()
	await _probe.frames()
	log.clear()
	first.focus()
	await _probe.frames()
	second.focus()
	await _probe.frames()
	check(log == ["parent out", "first in", "parent in", "first out", "parent out", "second in", "parent in"], "focus transfer bubbles from the target to the parent")
	check(routed == ["capture", "target", "bubble"], "registered focus capture and bubble use the actual target and receiver")
	readings.focus = log.duplicate()
	parent_hook.dispose()
	first.focus()
	await _probe.frames()
	check(routed == ["capture", "target", "bubble", "capture"], "one-shot and explicit event unsubscription")
	second.focus()
	await _probe.frames()
	log.clear()
	removed.focus_in.connect(func():
		log.append("removed in")
		removed.dispose())
	removed.focus()
	await _probe.frames()
	check(not removed.is_live() and log == ["parent out", "removed in"], "removing the focused node stops further delivery on the captured route")

func check_scroll(panel: UI.YioContainer) -> void:
	var pane := panel.find("review-scroll") as UI.YioContainer
	var positions: Array[Vector2] = []
	pane.scroll_changed.connect(func(position: Vector2, _delta: Vector2): positions.append(position))
	check(pane.scroll_to(Vector2(0, 48), UI.ScrollBehavior.INSTANT), "instant scroll accepted")
	check(is_equal_approx(pane.scroll_position.y, 48), "read the immediate scroll position")
	await _probe.frames(2)
	check(positions == [Vector2(0, 48)], "instant scroll emits one change")
	check(pane.scroll_to(Vector2(0, 106)), "default smooth scroll accepted")
	await _probe.frames(4)
	check(pane.scroll_position.y > 48 and pane.scroll_position.y < 106, "smooth scroll advances through intermediate positions")
	await _probe.frames(30)
	check(is_equal_approx(pane.scroll_position.y, 106) and positions.back().y == 106, "smooth scroll settles at its target")
	readings.scroll = [48, pane.scroll_position.y, positions.size()]

func check_styles(stage: Stage, panel: UI.YioContainer, stock: int) -> void:
	var plate := panel.find("supply-status") as UI.YioContainer
	var sheet := stage.style_sheet
	var source_color: Color = plate.computed.background
	var coral := sheet.add(".supply-api { --watch-ink: #ef896b }")
	var gold := sheet.add(".supply-api { --watch-ink: #f4bd54 }")
	await _probe.frames()
	check(coral != null and gold != null and plate.computed.background == Color("#f4bd54"), "last runtime rule replaces the current watch color")
	check(sheet.add(".supply-status[ { color:red }") == null and sheet.last_error.line > 0, "invalid runtime rule has a line diagnostic")
	check(gold.dispose() and not gold.dispose(), "remove one rule group once")
	await _probe.frames()
	check(plate.computed.background == Color("#ef896b"), "removing latest runtime rule restores previous color")
	var view := panel.style
	check(view.set_var("--watch-ink", Color("#80b6a0")), "set_var Color")
	check(view.set_var("--supply-width", UI.Length.px(stock * 3)), "set_var pixel Length")
	check(view.set_var("--supply-opacity", 0.5), "set_var number")
	check(view.set_var("--supply-height", "28px"), "set_var string")
	check(not view.set_var("--invalid-length", UI.Length.auto()) and not view.set_var("invalid-name", "1px"), "invalid length unit and custom property name rejected")
	await _probe.frames()
	check(plate.computed.background == Color("#80b6a0") and is_equal_approx(plate.computed.opacity, 0.5), "inherited color and unitless number change resolved paint")
	check(plate.rect.size.is_equal_approx(Vector2(stock * 3, 28)), "typed pixel length and raw string change resolved size")
	check(view.set_var("--supply-width", UI.Length.pct(50)), "set_var percentage Length")
	await _probe.frames()
	check(is_equal_approx(plate.rect.size.x, panel.rect.size.x * 0.5), "percentage variable resolves against its container")
	var override_size := plate.rect.size
	for property in ["--watch-ink", "--supply-width", "--supply-opacity", "--supply-height"]:
		check(view.remove_var(property), "remove local variable " + property)
	await _probe.frames()
	check(plate.computed.background == Color("#ef896b") and plate.rect.size.is_equal_approx(Vector2(64, 24)), "remove variable restores sheet and author fallbacks")
	check(sheet.clear() and not coral.dispose(), "clear retires every runtime rule")
	await _probe.frames()
	check(plate.computed.background == source_color and plate.computed.opacity == 1.0, "clear preserves author CSS")
	readings.styles = {"source": source_color.to_html(false), "restored": plate.computed.background.to_html(false),
		"percent_width": override_size.x, "string_height": override_size.y}

func check_animation(panel: UI.YioContainer) -> void:
	var plate := panel.find("supply-status") as UI.YioContainer
	var log: Array[String] = []
	var retired: Array[UI.AnimationHandle] = []
	for index in 6:
		var animation := plate.play("pulse", 0.4)
		check(animation != null, "play animation with explicit duration")
		animation.on_end(func(): log.append("end %d" % index))
		retired.append(animation)
	var last := retired.pop_back() as UI.AnimationHandle
	for animation in retired:
		check(not animation.is_playing and animation.ended.get_connections().is_empty(), "replacement retires the previous animation's callbacks immediately")
	last.on_key(0.25, func(): log.append("A"))
	last.on_key(0.75, func(): log.append("B"))
	last.on_hook("half", func(): log.append("half"))
	await _probe.frames(32)
	check(log == ["A", "half", "B", "end 5"], "distinct keys, named hook and a single natural completion")
	check(last.ended.get_connections().is_empty() and plate._api()._animations.is_empty(), "completed and replaced handles released")
	var default_play := plate.play("pulse")
	await _probe.frames(32)
	check(default_play != null and default_play.is_playing, "name-only Play lasts the default one second")
	default_play.stop()
	readings.animation = log

func check_layout_and_stage(stage: Stage, panel: UI.YioContainer) -> void:
	var status := panel.require_node("supply-status", UI.YioContainer) as UI.YioContainer
	check(panel.try_get("supply-status", UI.ActionButton) == null, "typed lookup rejects a different wrapper")
	check(panel.query("div.supply-status") == [status] and panel.query(UI.ActionButton) == panel.query("button"), "selector and typed query overloads")
	check(panel.context == stage and stage.page_root().parent == stage.root, "page owns its root and stage context")
	var original := status.geometry.layout_rect
	status.transform.position = Vector2(12, 8)
	status.transform.origin = Vector2(4, 4)
	status.transform.scale = Vector2(1.5, 1.25)
	await _probe.frames()
	var point := Vector2(6, 7)
	var rect := Rect2(4, 4, 10, 12)
	var point_roundtrip: Vector2 = status.geometry.global_to_local(status.geometry.local_to_global(point))
	var rect_roundtrip: Rect2 = status.geometry.global_to_local(status.geometry.local_to_global(rect))
	check(status.geometry.layout_rect == original and status.geometry.world_rect.size.x > original.size.x, "transform affects world bounds without changing layout")
	check(point_roundtrip.is_equal_approx(point) and rect_roundtrip.is_equal_approx(rect), "point and rect geometry overloads")
	status.transform.rotation = 0.4
	check(is_equal_approx(status.transform.rotation, 0.4) and status.transform.origin == Vector2(4, 4), "rotation preserves the specified origin")
	status.transform.rotation = 0
	status.transform.position = Vector2.ZERO
	status.transform.scale = Vector2.ONE
	status.style.width = UI.Length.px(112)
	var queue: Array[String] = []
	stage.call_next_frame(func(): queue.append("before"))
	stage.call_after_layout(func():
		queue.append("after")
		check(is_equal_approx(status.rect.size.x, 112), "post-layout callback reads updated inline width"))
	stage.call_later(0.03, func(): queue.append("timer"))
	await _probe.frames(5)
	check(queue == ["before", "after", "timer"], "stage schedules each callback once")
	var issue := panel.find("review-issue") as UI.ActionButton
	var next_layout: Array[float] = []
	issue.clicked.connect(func():
		status.style.width = UI.Length.px(116)
		stage.call_after_layout(func(): next_layout.append(status.rect.size.x)), CONNECT_ONE_SHOT)
	_probe.click(issue)
	await _probe.frames()
	check(next_layout == [116.0], "after-layout callback queued by input waits for the next layout")
	status.style.width = null
	var text := stage.create(UI.Text) as UI.Text
	var draft := stage.create(UI.AbsolutePanel) as UI.AbsolutePanel
	check(draft != null and text != null and draft.parent == null and text.parent == null, "create typed detached drafts")
	if draft and text:
		text.text = "Rations"
		check(draft.add_child(text) and draft.text_content == "Rations", "read descendant text from a draft")
		draft.text_content = "Rations issued"
		check(draft.child_at(0) == text and text.text == "Rations issued", "single text wrapper survives replacement")
		draft.dispose()
		check(not text.is_live(), "disposing draft retires child wrapper")
	var measured := stage.measure_text("Rations issued", "Godot theme", 16.0)
	var wrapped := stage.measure_text("Rations issued", "Godot theme", 16.0, 26.0)
	check(measured != null and wrapped != null and measured.line_count == 1 and wrapped.line_count > 1 and wrapped.h > measured.h, "measure_text default and bounded-width forms")
	readings.stage_callbacks = queue
	readings.input_after_layout = next_layout
	readings.geometry = [point_roundtrip.x, point_roundtrip.y, rect_roundtrip.size.x, rect_roundtrip.size.y]

func check_package(stage: Stage, panel: UI.YioContainer) -> void:
	var bytes := FileAccess.get_file_as_bytes(stage.assets.root.path_join("ui/expedition.pkg.bin"))
	var package := stage.load_package("review-copy", bytes)
	check(package != null and package.name == "review-copy", "load a second package from binary bytes")
	if not package:
		return
	check(stage.load_package(package.name, bytes) == null, "duplicate package registration rejected")
	var template := package.get_template("depot")
	var depot := template.instantiate() if template else null
	check(template != null and template.name == "depot" and depot != null and depot.parent == null, "package template produces a detached depot")
	if depot:
		check(panel.add_child(depot) and depot.find("stock") is UI.Text, "mount the instantiated depot")
	check(stage.unload_package(package.name) and package.instantiate("depot") == null and template.instantiate() == null, "unload removes package templates")
	if depot:
		check(depot.is_live() and depot.parent == panel, "unload preserves mounted instances")
		depot.dispose()

func check_templates(panel: UI.YioContainer) -> void:
	var list := panel.find("review-template-list") as UI.ListView
	var regular := panel.get_template("regular-order")
	var priority := panel.get_template("priority-order")
	var cloned := priority.instantiate() if priority else null
	check(regular != null and priority != null and cloned is UI.ListItem and cloned.has_class("priority"), "inline list template clones into a typed row")
	if cloned:
		cloned.dispose()
	if not regular or not priority:
		return
	check(not list.set_item_count(2), "multiple templates need an explicit choice")
	var orders := [{"name": "Rations", "priority": false}, {"name": "Lamp oil", "priority": true}]
	var observed: Dictionary = {}
	list.item_template = regular
	list.template_selector = func(index: int): return priority if orders[index].priority else regular
	list.item_exit_class = "order-exit"
	list.item_exit_class = "two classes"
	check(list.item_exit_class == "order-exit", "exit class validates one class token")
	list.bind_item.connect(func(row: UI.ListItem, index: int):
		var urgent := row.has_class("priority")
		var label := row.find("priority-label" if urgent else "regular-label") as UI.Text
		label.text = orders[index].name
		observed[index] = [urgent, label.text])
	check(list.set_item_count(orders.size()), "enter a list with a template selector")
	await _probe.frames(4)
	check(observed.get(0) == [false, "Rations"] and observed.get(1) == [true, "Lamp oil"], "bound two data records with the selected row templates")
	var queried_indices: Array[int] = []
	for row: UI.ListItem in list.query(UI.ListItem):
		if row.index >= 0:
			queried_indices.append(row.index)
	queried_indices.sort()
	check(queried_indices == [0, 1], "M2 base Container query sees the bound list rows")
	readings.query_bound_rows = queried_indices
	orders.reverse()
	check(list.notify_moved(1, 0) and list.refresh_items(), "move selected templates and refresh using the no-argument form")
	await _probe.frames(4)
	check(observed.get(0) == [true, "Lamp oil"] and observed.get(1) == [false, "Rations"], "reordered data keeps its corresponding shape")
	readings.list_templates = [observed.get(0), observed.get(1)]

func check_tween(panel: UI.YioContainer) -> void:
	var status := panel.find("supply-status") as UI.YioContainer
	var tags: Array[int] = []
	status.tween_complete.connect(func(_property: String, tag: int): tags.append(tag))
	var width := status.tween(UI.TweenChannel.WIDTH)
	check(not width.from_px(64).to_pct(50).start(), "reject mixed width domains")
	check(width.from_px(64).to_px(96).duration(0.12).delay(0.02).ease(UI.EaseKind.LINEAR).tag(41).start(), "start marked pixel tween")
	await _probe.frames(15)
	check(is_equal_approx(status.rect.size.x, 96), "pixel width tween reaches the target")
	check(width.from_pct(20).to_pct(30).tag(42).start(), "start percentage tween")
	await _probe.frames(15)
	check(is_equal_approx(status.rect.size.x, panel.rect.size.x * 0.3), "percentage width tween resolves endpoints")
	check(width.from_vw(8).to_vw(12).tag(43).start(), "start viewport length tween")
	await _probe.frames(15)
	check(is_equal_approx(status.rect.size.x, 96), "viewport length tween resolves endpoints")
	var completion: Array[String] = []
	var fade := status.tween(UI.TweenChannel.OPACITY).from_values(1.0).to_values([0.6]).duration(0.05)
	fade.on_complete(func(_target: UI.Element): completion.append("old"))
	check(fade.start(), "start tween with callback")
	fade.repeat(1, true).ease_bezier(0.25, 0.1, 0.25, 1.0).tag(44)
	fade.on_complete(func(target: UI.Element): completion.append(target.id))
	check(fade.start(), "replace tween on the same channel and play one yoyo repeat")
	await _probe.frames(12)
	check(tags == [41, 42, 43, 44] and completion == ["supply-status"], "only the current tween completes and emits its public tag once")
	var shadow := UI.TweenShadow.new(Vector2(0, 2), 4, 1, Color("#203428"))
	var blur := status.tween(UI.TweenChannel.BOX_SHADOW).from_shadow([shadow]).to_shadow([shadow]).duration(0.05).tag(45)
	check(blur.start(), "boxed shadow overload accepts typed layers")
	await _probe.frames(8)
	check(tags == [41, 42, 43, 44, 45], "shadow tween completes once")
	readings.tween_tags = tags
