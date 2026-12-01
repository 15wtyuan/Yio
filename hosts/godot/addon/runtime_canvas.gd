extends RefCounted

const PAINT := preload("res://addons/yio/runtime_canvas.gdshader")

var _items: Dictionary = {}
var _glyphs: Dictionary = {}
var _materials: Dictionary = {}
var _root := RID()

func apply(parent: RID, assets: RefCounted, frame: Dictionary, transform := Transform2D.IDENTITY) -> void:
	if not _root.is_valid():
		_root = RenderingServer.canvas_item_create()
		RenderingServer.canvas_item_set_parent(_root, parent)
	RenderingServer.canvas_item_set_transform(_root, transform)
	for page: Dictionary in frame.glyphs:
		var image := Image.create_from_data(page.width, page.height, false, Image.FORMAT_R8, page.pixels)
		if _glyphs.has(page.path):
			# Existing text commands still reference this RID when a later frame adds glyphs.
			_glyphs[page.path].update(image)
		else:
			_glyphs[page.path] = ImageTexture.create_from_image(image)
	for id: int in frame.removed:
		RenderingServer.free_rid(_items[id].rid)
		_items.erase(id)
	for row: Dictionary in frame.rows:
		if not _items.has(row.id):
			var rid := RenderingServer.canvas_item_create()
			RenderingServer.canvas_item_set_parent(rid, _root)
			_items[row.id] = {"rid": rid, "texture": null}
		var item: Dictionary = _items[row.id]
		RenderingServer.canvas_item_set_transform(item.rid, row.transform)
		RenderingServer.canvas_item_set_draw_index(item.rid, row.order)
		RenderingServer.canvas_item_set_modulate(item.rid, Color(1, 1, 1, row.alpha))
		if row.has("points"):
			_upload(item, row, assets)

func _upload(item: Dictionary, row: Dictionary, assets: RefCounted) -> void:
	var uvs: PackedVector2Array = row.uvs
	var texture: Texture2D = _glyphs.get(row.texture)
	if texture == null and not row.texture.is_empty():
		var sprite: AtlasTexture = assets.sprite(row.texture)
		if sprite != null:
			texture = sprite.atlas
			var size := texture.get_size()
			var region := Rect2(sprite.region.position / size, sprite.region.size / size)
			# Sprite UVs start at the bottom left. Glyph UVs are already in Godot page coordinates.
			for i in uvs.size():
				uvs[i] = region.position + region.size * Vector2(uvs[i].x, 1.0 - uvs[i].y)
		else:
			push_error("Yio: missing atlas sprite " + row.texture)
	RenderingServer.canvas_item_clear(item.rid)
	item.texture = texture
	RenderingServer.canvas_item_set_material(item.rid, _material(row.program))
	RenderingServer.canvas_item_add_triangle_array(item.rid, row.indices, row.points, row.colors, uvs,
		PackedInt32Array(), PackedFloat32Array(), texture.get_rid() if texture != null else RID())

func _material(program: int) -> RID:
	if program not in [1, 2, 8]:
		return RID()
	if not _materials.has(program):
		var paint := ShaderMaterial.new()
		paint.shader = PAINT
		paint.set_shader_parameter("program", program)
		_materials[program] = paint
	return _materials[program].get_rid()

func _notification(what: int) -> void:
	if what == NOTIFICATION_PREDELETE:
		for item: Dictionary in _items.values():
			RenderingServer.free_rid(item.rid)
		if _root.is_valid():
			RenderingServer.free_rid(_root)
