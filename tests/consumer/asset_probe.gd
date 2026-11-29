extends Node2D

const Library = preload("res://addons/yio/assets.gd")
var library := Library.new()
var image: Sprite2D

func _ready() -> void:
	var error := library.open()
	if not error.is_empty():
		return fail(error)
	if "--hot" in OS.get_cmdline_user_args():
		return verify_live_reload()
	var family: Font = library.font()
	if family == null:
		return fail("missing default font")
	image = Sprite2D.new()
	image.centered = false
	image.scale = Vector2(6,6)
	add_child(image)
	var label := Label.new()
	label.text = "装备 · Atlas"
	label.position = Vector2(85,24)
	label.add_theme_font_override("font", family)
	add_child(label)
	var screen := OS.get_cmdline_user_args()
	var samples := []
	var first_page: RID
	for key in ["icons/a.png","icons/b.png","icons/a.png"]:
		image.texture = null
		library.retain_sprites(PackedStringArray([key]))
		var texture := library.sprite(key)
		if texture == null or texture.region.size != Vector2(12,12):
			return fail("missing region " + key)
		if samples.size() == 0:
			first_page = texture.atlas.get_rid()
		elif samples.size() == 2 and texture.atlas.get_rid() == first_page:
			return fail("evicted page reused old texture")
		image.texture = texture
		await get_tree().process_frame
		await get_tree().process_frame
		var color := ""
		if not screen.is_empty():
			await RenderingServer.frame_post_draw
			var frame := get_viewport().get_texture().get_image()
			color = frame.get_pixel(24,24).to_html(false)
			if samples.size() == 2 and frame.save_png(screen[0]) != OK:
				return fail("could not save image")
		samples.append({"sprite":key,"loads":library.loads,"evictions":library.evictions,"resident":library.resident_pages(),"pixel":color})
	print("YIO_ASSETS ",JSON.stringify({"samples":samples,"font":family.get_font_name(),"fallbacks":family.fallbacks.size(),"root":library.root}))
	get_tree().quit()

func verify_live_reload() -> void:
	var active := "res://yio_resources/active.json"
	var revised := FileAccess.get_file_as_bytes(active)
	var previous := FileAccess.get_file_as_bytes("res://first-active.json")
	var samples := []
	for generation in [previous, revised]:
		var file := FileAccess.open(active, FileAccess.WRITE)
		file.store_buffer(generation)
		file.close()
		var error := library.open()
		if not error.is_empty():
			return fail(error)
		var image_before := library.resident_pages()
		var sprite := library.sprite("icons/a.png")
		if sprite == null or library.font() == null:
			return fail("missing resource after reopening " + library.root)
		var pixel := ""
		if DisplayServer.get_name() != "headless":
			pixel = sprite.get_image().get_pixel(3,3).to_html(false)
		samples.append({"before":image_before,"after":library.resident_pages(),
			"pixel":pixel,"font":library.font().get_font_name()})
	print("YIO_HOT ", JSON.stringify(samples))
	get_tree().quit()

func fail(reason: String) -> void:
	push_error(reason)
	get_tree().quit(1)
