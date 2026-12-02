extends RefCounted

const FILTER := preload("res://addons/yio/runtime_group.gdshader")
const IDENTITY_ROWS := [Vector4(1,0,0,0), Vector4(0,1,0,0), Vector4(0,0,1,0)]

var surfaces: Dictionary = {}

func update(stage: Control, groups: Array, root: RID, layout: Transform2D, mounts: Dictionary) -> void:
	if groups.is_empty():
		return
	var viewport := stage.get_viewport()
	var screen := viewport.get_screen_transform()
	screen.origin -= screen.origin.floor()
	var stage_to_screen := screen * stage.get_canvas_transform() * _draw_transform(stage) * layout
	var visible := Rect2()
	if stage_to_screen.determinant() != 0.0 and stage.is_visible_in_tree():
		visible = screen * viewport.get_visible_rect()
	for row: Dictionary in groups:
		var surface: Dictionary = surfaces.get(row.id, {})
		if surface.is_empty():
			surface = _create()
			surfaces[row.id] = surface
		var target := root
		var parent_view := viewport.get_viewport_rid()
		var limit := visible
		var to_screen := stage_to_screen
		var mount: SubViewport = mounts.get(row.mount)
		if mount:
			target = mount.world_2d.canvas
			parent_view = mount.get_viewport_rid()
			limit = Rect2(Vector2.ZERO, Vector2(mount.size))
			to_screen = Transform2D.IDENTITY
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
		var bounds := (to_screen * Rect2(row.bounds)).intersection(limit)
		if surface.visible != bounds.has_area():
			surface.visible = bounds.has_area()
			RenderingServer.canvas_item_set_visible(surface.quad, surface.visible)
			RenderingServer.viewport_set_active(surface.viewport, surface.visible)
		if not surface.visible:
			surface.rect = Rect2()
			continue
		# Every nesting level samples the same screen pixels, including the stage's fractional offset.
		var origin := bounds.position.floor() - Vector2.ONE
		var end := bounds.end.ceil() + Vector2.ONE
		var size_px := Vector2i(end - origin).max(Vector2i(2,2))
		var rect := Rect2(origin, Vector2(size_px))
		if surface.rect != rect or surface.transform != to_screen:
			if surface.size != size_px:
				RenderingServer.viewport_set_size(surface.viewport, size_px.x, size_px.y)
				surface.size = size_px
			var transform := to_screen
			transform.origin -= origin
			RenderingServer.viewport_set_canvas_transform(surface.viewport, surface.canvas, transform)
			RenderingServer.canvas_item_set_transform(surface.quad, to_screen.affine_inverse())
			RenderingServer.canvas_item_clear(surface.quad)
			RenderingServer.canvas_item_add_texture_rect(surface.quad, rect, RenderingServer.viewport_get_texture(surface.viewport))
			surface.rect = rect
			surface.transform = to_screen
		if surface.alpha != row.alpha:
			surface.material.set_shader_parameter("group_alpha", row.alpha)
			surface.alpha = row.alpha
		if surface.rows != row.rows:
			_set_rows(surface, row.rows)
			surface.rows = row.rows

static func _draw_transform(stage: Control) -> Transform2D:
	if not stage.get_viewport().gui_snap_controls_to_pixels:
		return stage.get_global_transform()
	# Control snaps its RID origin at draw time. get_global_transform() retains layout coordinates.
	var transform := Transform2D.IDENTITY
	var item: CanvasItem = stage
	while item != null:
		var local := item.get_transform()
		if item is Control and absf(sin(item.rotation * 4.0)) < 0.00001:
			local.origin = (local.origin + Vector2(0.5, 0.5)).floor()
		transform = local * transform
		if item.top_level:
			break
		item = item.get_parent() as CanvasItem
	return transform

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
	return {"viewport": view, "canvas": canvas, "quad": quad, "material": material,
		"parent": RID(), "parent_view": RID(), "size": Vector2i.ZERO, "rect": Rect2(),
		"transform": Transform2D.IDENTITY, "rows": null, "alpha": -1.0, "order": -1, "lookup": null, "visible": false}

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
	var retired: Array[Dictionary] = []
	for id: int in surfaces.keys():
		if not live.has(id):
			retired.append(surfaces[id])
			surfaces.erase(id)
	_free_surfaces(retired)

static func _free_surfaces(retired: Array) -> void:
	for surface: Dictionary in retired:
		RenderingServer.viewport_set_active(surface.viewport, false)
		RenderingServer.viewport_set_parent_viewport(surface.viewport, RID())
		RenderingServer.canvas_item_set_parent(surface.quad, RID())
	for surface in retired:
		for key in ["quad", "canvas", "viewport"]:
			RenderingServer.free_rid(surface[key])

func _notification(what: int) -> void:
	if what == NOTIFICATION_PREDELETE and not surfaces.is_empty():
		_free_surfaces(surfaces.values())
