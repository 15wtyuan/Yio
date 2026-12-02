extends Node

func _ready() -> void:
	run.call_deferred()

func run() -> void:
	var args := OS.get_cmdline_user_args()
	var tree := get_tree()
	var root := tree.root
	# The dummy display reports 64x64 even when --resolution is supplied.
	root.content_scale_size = Vector2i(760, 400)
	root.content_scale_mode = Window.CONTENT_SCALE_MODE_CANVAS_ITEMS
	root.content_scale_aspect = Window.CONTENT_SCALE_ASPECT_IGNORE
	var inventory := args[0] == "inventory"
	await tree.process_frame
	var game := tree.current_scene
	var stage: Control = game.get_node("Stage") if inventory else game
	var result := {}
	var sample: Vector2
	if inventory:
		var states := [state(game, stage)]
		for id in ["flint", "journal"]:
			var button: Dictionary = stage.element(id)
			if button.is_empty():
				tree.quit(2)
				return
			var point: Vector2 = button.rect.get_center()
			var motion := InputEventMouseMotion.new()
			motion.position = point
			root.push_input(motion, true)
			for pressed in [true, false]:
				var click := InputEventMouseButton.new()
				click.position = point
				click.button_index = MOUSE_BUTTON_LEFT
				click.pressed = pressed
				click.button_mask = MOUSE_BUTTON_MASK_LEFT if pressed else 0
				root.push_input(click, true)
			await tree.process_frame
			states.append(state(game, stage))
		result.states = states
		sample = stage.element("journal").rect.position + Vector2(4, 4)
	else:
		var title: Dictionary = stage.element("title")
		var swatch: Dictionary = stage.element("swatch")
		if title.is_empty() or swatch.is_empty():
			tree.quit(2)
			return
		result = {"path": stage.page_path, "viewport": str(root.get_visible_rect()), "stage": str(stage.size), "title": title.text, "swatch": swatch.background.to_html(false),
			"width": swatch.rect.size.x, "height": swatch.rect.size.y}
		var page: Rect2 = stage.element("page").rect
		result.page_size = [page.size.x, page.size.y]
		sample = swatch.rect.get_center()
	if args.size() == 3 and args[1] == "--lease-check":
		var previous: String = stage.assets.root
		var command := PackedStringArray(["--root", ProjectSettings.globalize_path("res://"), "build", "main"])
		result.rebuild = OS.execute(args[2], command)
		result.retained_while_open = FileAccess.file_exists(previous.path_join("page.pkg.bin"))
		stage.close_page()
		result.after_close = OS.execute(args[2], command)
		result.retired_after_close = not DirAccess.dir_exists_absolute(previous)
	elif args.size() > 1:
		await RenderingServer.frame_post_draw
		var image := root.get_texture().get_image()
		if image == null or image.save_png(args[1]) != OK:
			tree.quit(3)
			return
		result.pixel = image.get_pixelv(Vector2i(sample)).to_html(false)
	print("YIO_RESULT " + JSON.stringify(result))
	tree.quit()

func state(game: Node, stage: Control) -> Dictionary:
	var button: Dictionary = stage.element(game.selected_id)
	var colors := {}
	for id in ["compass", "journal", "flint"]:
		colors[id] = stage.element(id).background.to_html(false)
	return {"id": game.selected_id, "button": button.text, "name": stage.element("detail-name").text,
		"description": stage.element("detail-description").text, "colors": colors}
