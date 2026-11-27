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
	await tree.process_frame
	var stage := tree.current_scene
	var result := {}
	var sample: Vector2
	var title: Dictionary = stage.element("title")
	var swatch: Dictionary = stage.element("swatch")
	if title.is_empty() or swatch.is_empty():
		tree.quit(2)
		return
	result = {"path": stage.page_path, "viewport": str(root.get_visible_rect()), "stage": str(stage.size), "title": title.text, "swatch": swatch.background.to_html(false),
		"width": swatch.rect.size.x, "height": swatch.rect.size.y}
	sample = swatch.rect.get_center()
	if args.size() > 1:
		await RenderingServer.frame_post_draw
		var image := root.get_texture().get_image()
		if image == null or image.save_png(args[1]) != OK:
			tree.quit(3)
			return
		result.pixel = image.get_pixelv(Vector2i(sample)).to_html(false)
	print("YIO_RESULT " + JSON.stringify(result))
	tree.quit()
