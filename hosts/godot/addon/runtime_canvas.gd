extends RefCounted

const PAINT := preload("res://addons/yio/runtime_canvas.gdshader")
const Groups := preload("res://addons/yio/runtime_groups.gd")

var _items: Dictionary = {}
var _glyphs: Dictionary = {}
var _shared: Dictionary = {}
var _clips: Dictionary = {}
var _groups := Groups.new()
var _mesh_uploads := 0
var _root := RID()
var _layout := Transform2D.IDENTITY
var mounts: Dictionary[int, SubViewport] = {}

func apply(stage: Control, assets: RefCounted, frame: Dictionary, layout := Transform2D.IDENTITY) -> void:
	if not _root.is_valid():
		_root = RenderingServer.canvas_item_create()
		RenderingServer.canvas_item_set_parent(_root, stage.get_canvas_item())
		# Paint the page before the stage's normal child nodes, including a child at index zero.
		RenderingServer.canvas_item_set_draw_index(_root, -1)
	if _layout != layout:
		_layout = layout
		RenderingServer.canvas_item_set_transform(_root, layout)
	for path: String in frame.removed_glyphs:
		_glyphs.erase(path)
	for page: Dictionary in frame.glyphs:
		var image := Image.create_from_data(page.width, page.height, false, Image.FORMAT_R8, page.pixels)
		if _glyphs.has(page.path):
			# Existing text commands still reference this RID when a later frame adds glyphs.
			_glyphs[page.path].update(image)
		else:
			_glyphs[page.path] = ImageTexture.create_from_image(image)
	for id: int in frame.removed:
		var item: Dictionary = _items[id]
		_release_shared(item)
		RenderingServer.free_rid(item.rid)
		_items.erase(id)
	_groups.update(stage, frame.groups, _root, layout, mounts)
	for row: Dictionary in frame.rows:
		if not _items.has(row.id):
			_items[row.id] = {"rid": RenderingServer.canvas_item_create(), "texture": null,
				"path": "", "shared": -1, "material": null, "clip": 0, "params": {}, "parent": RID()}
		var item: Dictionary = _items[row.id]
		var mount: SubViewport = mounts.get(row.mount)
		var parent := mount.world_2d.canvas if mount else _root
		if row.group != 0:
			parent = _groups.surfaces[row.group].canvas
		if item.parent != parent:
			RenderingServer.canvas_item_set_parent(item.rid, parent)
			item.parent = parent
		RenderingServer.canvas_item_set_transform(item.rid, row.transform)
		RenderingServer.canvas_item_set_draw_index(item.rid, row.order)
		RenderingServer.canvas_item_set_modulate(item.rid, Color(1, 1, 1, row.alpha))
		var source: SubViewport = assets.texture_views.get(row.get("texture", item.path))
		if source != null:
			# Transparent viewports store premultiplied RGB; atlas PNGs store straight RGB.
			row.params.source_premultiplied = true
			# Draw the external texture before the viewport that composites this slot.
			var target_view := mount.get_viewport_rid() if mount else stage.get_viewport().get_viewport_rid()
			if row.group != 0:
				target_view = _groups.surfaces[row.group].viewport
			RenderingServer.viewport_set_parent_viewport(source.get_viewport_rid(), target_view)
		_material(item, row, frame.clips)
		if row.has("points"):
			_upload(item, row, assets)
	if _clips != frame.clips:
		# An ancestor's clip can move even when the child's mesh and header were skipped.
		for item: Dictionary in _items.values():
			if item.clip != 0 and _clips.get(item.clip) != frame.clips.get(item.clip):
				_set_clip(item.material, frame.clips.get(item.clip, {}))
		_clips = frame.clips
	if not frame.rows.is_empty() or not frame.removed.is_empty():
		var keys := PackedStringArray()
		for item: Dictionary in _items.values():
			if not item.path.is_empty():
				keys.append(item.path)
		assets.retain_sprites(keys)
	_groups.sweep(frame.groups)

func _upload(item: Dictionary, row: Dictionary, assets: RefCounted) -> void:
	var uvs: PackedVector2Array = row.uvs
	var texture: Texture2D = _glyphs.get(row.texture)
	if texture == null and not row.texture.is_empty():
		texture = assets.external_texture(row.texture)
		var region := Rect2(0, 0, 1, 1)
		if texture == null:
			var sprite: AtlasTexture = assets.sprite(row.texture)
			if sprite != null:
				texture = sprite.atlas
				var size := texture.get_size()
				region = Rect2(sprite.region.position / size, sprite.region.size / size)
			else:
				push_error("Yio: missing texture " + row.texture)
		# Runtime image UVs start at the bottom left. Glyph UVs already address Godot page coordinates.
		for i in uvs.size():
			uvs[i] = region.position + region.size * Vector2(uvs[i].x, 1.0 - uvs[i].y)
	RenderingServer.canvas_item_clear(item.rid)
	item.texture = texture
	item.path = row.texture
	var texture_rid := texture.get_rid() if texture != null else RID()
	if row.has("paint_colors"):
		var arrays := []
		arrays.resize(Mesh.ARRAY_MAX)
		arrays[Mesh.ARRAY_VERTEX] = row.points
		arrays[Mesh.ARRAY_TEX_UV] = uvs
		arrays[Mesh.ARRAY_INDEX] = row.indices
		arrays[Mesh.ARRAY_CUSTOM0] = row.paint_colors
		var mesh := ArrayMesh.new()
		mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays, [], {},
			Mesh.ARRAY_CUSTOM_RGBA_FLOAT << Mesh.ARRAY_FORMAT_CUSTOM0_SHIFT)
		item.mesh = mesh
		RenderingServer.canvas_item_add_mesh(item.rid, mesh.get_rid(), Transform2D.IDENTITY, Color.WHITE, texture_rid)
	else:
		item.erase("mesh")
		RenderingServer.canvas_item_add_triangle_array(item.rid, row.indices, row.points, row.colors, uvs,
			PackedInt32Array(), PackedFloat32Array(), texture_rid)
	_mesh_uploads += 1

func _material(item: Dictionary, row: Dictionary, clips: Dictionary) -> void:
	var program: int = row.program
	if row.params.is_empty() and row.clip == 0:
		if item.shared == program:
			return
		_release_shared(item)
		item.material = null
		item.clip = 0
		item.params = {}
		var rid := RID()
		if program != 0:
			if not _shared.has(program):
				_shared[program] = {"material": _paint(program), "users": 0}
			_shared[program].users += 1
			rid = _shared[program].material.get_rid()
		item.shared = program
		RenderingServer.canvas_item_set_material(item.rid, rid)
		return
	_release_shared(item)
	var material: ShaderMaterial = item.material
	if material == null:
		material = _paint(program)
		item.material = material
		RenderingServer.canvas_item_set_material(item.rid, material.get_rid())
	else:
		material.set_shader_parameter("program", program)
	for key: String in item.params:
		if not row.params.has(key):
			material.set_shader_parameter(key, null)
	for key: String in row.params:
		if item.params.get(key) != row.params[key]:
			material.set_shader_parameter(key, row.params[key])
	item.params = row.params
	if item.clip != row.clip:
		_set_clip(material, clips.get(row.clip, {}))
		item.clip = row.clip
	if row.clip != 0:
		var t: Transform2D = row.transform
		material.set_shader_parameter("design_x", Vector4(t.x.x, t.y.x, t.origin.x, 0))
		material.set_shader_parameter("design_y", Vector4(t.x.y, t.y.y, t.origin.y, 0))

func _paint(program: int) -> ShaderMaterial:
	var material := ShaderMaterial.new()
	material.shader = PAINT
	material.set_shader_parameter("program", program)
	return material

func _set_clip(material: ShaderMaterial, uniforms: Dictionary) -> void:
	material.set_shader_parameter("clip_count", 0.0)
	for key: String in uniforms:
		material.set_shader_parameter(key, uniforms[key])

func _release_shared(item: Dictionary) -> void:
	var program: int = item.shared
	if program > 0:
		_shared[program].users -= 1
		if _shared[program].users == 0:
			_shared.erase(program)
	item.shared = -1

func glyph_page(index: int) -> Texture2D:
	return _glyphs.get("yio://font-atlas/p" + str(index))

func resource_counts() -> Dictionary:
	var materials := _shared.size() + _groups.surfaces.size()
	for item: Dictionary in _items.values():
		if item.material != null:
			materials += 1
	return {"items": _items.size(), "groups": _groups.surfaces.size(), "materials": materials,
		"glyph_pages": _glyphs.size(), "mesh_uploads": _mesh_uploads}

func clear() -> void:
	_free_canvas(_items, _groups, _root)
	_root = RID()
	_layout = Transform2D.IDENTITY
	_items.clear()
	_shared.clear()
	_glyphs.clear()
	_clips = {}
	_mesh_uploads = 0

static func _free_canvas(items: Dictionary, groups: Groups, root: RID) -> void:
	for item: Dictionary in items.values():
		RenderingServer.free_rid(item.rid)
	groups.sweep([])
	if root.is_valid():
		RenderingServer.free_rid(root)

func _notification(what: int) -> void:
	if what == NOTIFICATION_PREDELETE and _root.is_valid():
		_free_canvas(_items, _groups, _root)
