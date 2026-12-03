extends Node

const EditorModel := preload("res://editor_model.gd")

func _ready() -> void:
	get_window().content_scale_size = Vector2i(960, 640)
	get_window().content_scale_mode = Window.CONTENT_SCALE_MODE_CANVAS_ITEMS
	run.call_deferred()

func frames() -> void:
	await get_tree().process_frame
	await get_tree().process_frame

func click(point: Vector2, split := true) -> void:
	var motion := InputEventMouseMotion.new()
	motion.position = point
	get_viewport().push_input(motion, true)
	for pressed: bool in [true, false]:
		var event := InputEventMouseButton.new()
		event.position = point
		event.button_index = MOUSE_BUTTON_LEFT
		event.button_mask = MOUSE_BUTTON_MASK_LEFT if pressed else 0
		event.pressed = pressed
		get_viewport().push_input(event, true)
		if split or not pressed:
			await frames()

func edit_and_reopen(game: Node, stage: Control) -> Dictionary:
	await frames()
	var root = stage.page_root()
	var button = root.find("collect")
	var parent = button.parent
	var index: int = parent.get_child_index(button)
	var original_position := stage.position
	var original_point: Vector2 = game.Point()
	stage.position += Vector2(48, 72)
	await frames()
	var point: Vector2 = game.Point()
	var offset := point - original_point
	var calls := {"activated": 0, "root_released": 0, "button_released": 0}
	var activated := func(id): calls.activated += int(id == "collect")
	stage.activated.connect(activated)
	root.released.connect(func(): calls.root_released += 1)
	button.released.connect(func(): calls.button_released += 1)
	var detached := []
	for split: bool in [false, true]:
		var clicks: int = game.Clicks()
		var activations: int = calls.activated
		button.down.connect(func(_p, _contact, _button): button.remove_from_parent(), CONNECT_ONE_SHOT)
		await click(point, split)
		var row := {"split": split, "detached": button.is_live() and button.parent == null,
			"clicks": game.Clicks() - clicks, "activated": calls.activated - activations}
		row.reattached = parent.insert_child(button, index)
		await frames()
		await click(point, split)
		row.fresh_clicks = game.Clicks() - clicks
		row.fresh_activated = calls.activated - activations
		detached.append(row)

	var clicks: int = game.Clicks()
	var activations: int = calls.activated
	var runtime: WeakRef = weakref(stage._document)
	game.ReopenOnClick()
	await click(point)
	var reopened := {"clicks": game.Clicks() - clicks, "activated": calls.activated - activations,
		"root_released": calls.root_released, "button_released": calls.button_released,
		"runtime_freed": runtime.get_ref() == null, "old_subscribers": button.get_signal_connection_list(&"clicked").size(),
		"new_subscribers": stage.page_root().find("collect").get_signal_connection_list(&"clicked").size(),
		"label": game.Label()}
	await click(game.Point())
	reopened.next_clicks = game.Clicks() - clicks - reopened.clicks
	reopened.next_activated = calls.activated - activations - reopened.activated
	stage.activated.disconnect(activated)
	clicks = game.Clicks()
	var edits: Dictionary = game.EditNodes()
	await click(point)
	edits.disposed_clicks = game.Clicks() - clicks
	edits.retired_clicks = game.RetiredClicks()
	game.Close()
	stage.position = original_position
	edits.rich_child_disposed = game.OpenEditor()
	return {"viewport_offset": [offset.x, offset.y], "detach": detached, "reopen": reopened, "edits": edits}

func run() -> void:
	var game := get_tree().current_scene
	var observations := []
	for index in 2:
		if index:
			game.Open()
		await frames()
		var point: Vector2 = game.Point()
		var stack = get_viewport().get_meta(&"_yio_stage_stack")
		var stage: Control = stack.owner
		var root = stage.page_root()
		var button = root.find("collect")
		var runtime: WeakRef = weakref(stage._document)
		var canvas: WeakRef = weakref(stage._canvas)
		var calls := {"activated": 0, "root_released": 0, "button_released": 0}
		var activated := func(id): calls.activated += int(id == "collect")
		stage.activated.connect(activated)
		root.released.connect(func(): calls.root_released += 1)
		button.released.connect(func(): calls.button_released += 1)
		var path := {"stages": stack.stages.size(), "stage": stage.get_script().resource_path,
			"runtime": stage._document.get_class(), "canvas": stage._canvas.get_script().resource_path,
			"page": stage.page_path, "subscribers": button.get_signal_connection_list(&"clicked").size()}
		var initial := [game.Label(), game.Selected()]
		await click(point)
		var clicked := [game.Label(), game.Selected(), game.Clicks()]
		var before: Dictionary = stage.resource_counts()
		game.Close()
		await click(point)
		stage.activated.disconnect(activated)
		observations.append({"initial": initial, "clicked": clicked, "after_close": game.Clicks(),
			"released": game.Released(), "retired_clicks": game.RetiredClicks(), "path": path,
			"calls": calls, "before": before, "after": stage.resource_counts(),
			"runtime_freed": runtime.get_ref() == null, "canvas_freed": canvas.get_ref() == null,
			"remaining_click_subscribers": button.get_signal_connection_list(&"clicked").size()})
	print("YIO_PAGE_LIFETIME ", JSON.stringify(observations))
	game.Open()
	var stack = get_viewport().get_meta(&"_yio_stage_stack")
	var edits := await edit_and_reopen(game, stack.owner)
	print("YIO_PAGE_EDITS ", JSON.stringify(edits))
	var driver: Node = stack.owner.get_parent()
	if driver.has_method("CheckBindingContracts"):
		print("YIO_BINDING_CONTRACTS ", JSON.stringify(driver.CheckBindingContracts()))
	var model := EditorModel.new()
	model.stage = stack.owner
	add_child(model)
