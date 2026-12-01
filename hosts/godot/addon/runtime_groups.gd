extends RefCounted

const FILTER := preload("res://addons/yio/runtime_group.gdshader")
const IDENTITY_ROWS := [Vector4(1,0,0,0), Vector4(0,1,0,0), Vector4(0,0,1,0)]

var surfaces: Dictionary = {}

func update(stage: Control, groups: Array) -> void:
	if groups.is_empty():
		return
	var viewport := stage.get_viewport()
	var mapping := stage.get_global_transform_with_canvas()
	var scale := stage.get_screen_transform().get_scale().abs().max(Vector2(0.001, 0.001))
	var visible := mapping.affine_inverse() * viewport.get_visible_rect() if mapping.determinant() != 0 else Rect2()
	for row: Dictionary in groups:
		var surface: Dictionary = surfaces.get(row.id, {})
		if surface.is_empty():
			surface = _create()
			surfaces[row.id] = surface
		var target := stage.get_canvas_item()
		var parent_view := viewport.get_viewport_rid()
		var limit := visible
		if row.parent != 0:
			var parent: Dictionary = surfaces[row.parent]
			target = parent.canvas
			parent_view = parent.viewport
			limit = parent.rect
		if surface.parent != target:
			RenderingServer.canvas_item_set_parent(surface.quad, target)
			surface.parent = target
		if surface.parent_view != parent_view:
			RenderingServer.viewport_set_parent_viewport(surface.viewport, parent_view)
			surface.parent_view = parent_view
		if surface.order != row.order:
			RenderingServer.canvas_item_set_draw_index(surface.quad, row.order)
			surface.order = row.order
		var bounds: Rect2 = row.bounds
		bounds = bounds.intersection(limit)
		if surface.visible != bounds.has_area():
			surface.visible = bounds.has_area()
			RenderingServer.canvas_item_set_visible(surface.quad, surface.visible)
		# Snap the offscreen origin to the same device pixel grid as its parent.
		var origin := (bounds.position * scale).floor() - Vector2.ONE
		var end := (bounds.end * scale).ceil() + Vector2.ONE
		var size_px := Vector2i(end - origin).max(Vector2i(2,2))
		var rect := Rect2(origin / scale, Vector2(size_px) / scale)
		if surface.rect != rect or surface.scale != scale:
			if surface.size != size_px:
				RenderingServer.viewport_set_size(surface.viewport, size_px.x, size_px.y)
				surface.size = size_px
			var transform := Transform2D(Vector2(scale.x, 0), Vector2(0, scale.y), -origin)
			RenderingServer.viewport_set_canvas_transform(surface.viewport, surface.canvas, transform)
			RenderingServer.canvas_item_clear(surface.quad)
			RenderingServer.canvas_item_add_texture_rect(surface.quad, rect, RenderingServer.viewport_get_texture(surface.viewport))
			surface.rect = rect
			surface.scale = scale
		if surface.alpha != row.alpha:
			surface.material.set_shader_parameter("group_alpha", row.alpha)
			surface.alpha = row.alpha
		if surface.rows != row.rows:
			_set_rows(surface, row.rows)
			surface.rows = row.rows

func _create() -> Dictionary:
	var canvas := RenderingServer.canvas_create()
	var view := RenderingServer.viewport_create()
	var quad := RenderingServer.canvas_item_create()
	var material := ShaderMaterial.new()
	material.shader = FILTER
	RenderingServer.canvas_item_set_material(quad, material.get_rid())
	RenderingServer.canvas_item_set_default_texture_filter(quad, RenderingServer.CANVAS_ITEM_TEXTURE_FILTER_NEAREST)
	RenderingServer.viewport_set_transparent_background(view, true)
	RenderingServer.viewport_attach_canvas(view, canvas)
	RenderingServer.viewport_set_update_mode(view, RenderingServer.VIEWPORT_UPDATE_ALWAYS)
	RenderingServer.viewport_set_active(view, true)
	return {"viewport": view, "canvas": canvas, "quad": quad, "material": material,
		"parent": RID(), "parent_view": RID(), "size": Vector2i.ZERO, "rect": Rect2(),
		"scale": Vector2.ZERO, "rows": null, "alpha": -1.0, "order": -1, "lookup": null, "visible": true}

func _set_rows(surface: Dictionary, rows: PackedVector4Array) -> void:
	var mat: ShaderMaterial = surface.material
	for i in 3:
		mat.set_shader_parameter(["row_r","row_g","row_b"][i], IDENTITY_ROWS[i] if rows.is_empty() else rows[i])
	var extra := maxi(0, rows.size() / 3 - 1)
	mat.set_shader_parameter("extra_ops", extra)
	if extra == 0:
		mat.set_shader_parameter("extra_rows", null)
		surface.lookup = null
		return
	# Preserve the per-function CSS channel clamp, including long filter chains.
	var width := 3 * ceili(extra / 256.0)
	var height := mini(extra, 256)
	var pixels := PackedVector4Array()
	pixels.resize(width * height)
	for i in extra:
		for j in 3:
			pixels[(i % 256) * width + (i / 256) * 3 + j] = rows[(i+1)*3 + j]
	var image := Image.create_from_data(width, height, false, Image.FORMAT_RGBAF, pixels.to_byte_array())
	var lookup: ImageTexture = surface.lookup
	if lookup != null and lookup.get_size() == Vector2(width,height):
		lookup.update(image)
	else:
		surface.lookup = ImageTexture.create_from_image(image)
		mat.set_shader_parameter("extra_rows", surface.lookup)

func sweep(groups: Array) -> void:
	if groups.size() == surfaces.size():
		return
	var live: Dictionary = {}
	for row: Dictionary in groups:
		live[row.id] = true
	for id: int in surfaces.keys():
		if not live.has(id):
			var surface: Dictionary = surfaces[id]
			for key in ["quad", "canvas", "viewport"]:
				RenderingServer.free_rid(surface[key])
			surfaces.erase(id)

func _notification(what: int) -> void:
	if what == NOTIFICATION_PREDELETE:
		for surface: Dictionary in surfaces.values():
			for key in ["quad", "canvas", "viewport"]:
				RenderingServer.free_rid(surface[key])
