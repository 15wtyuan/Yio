extends RefCounted

const CanvasTransform := preload("res://addons/yio/canvas_transform.gd")
# Each Viewport picks GUI targets independently, even when two viewports share a World2D.
const KEY := &"_yio_stage_stack"
var stages: Array[Control] = []
var owner: Control

static func join(stage: Control):
	var viewport := stage.get_viewport()
	var stack = viewport.get_meta(KEY) if viewport.has_meta(KEY) else null
	if stack == null:
		stack = new()
		viewport.set_meta(KEY, stack)
	stack.stages.append(stage)
	return stack

func remove(stage: Control) -> void:
	stages.erase(stage)
	if stages.is_empty():
		stage.get_viewport().remove_meta(KEY)
	refresh()

func refresh() -> void:
	var next: Control
	for stage in stages:
		if not stage._document or not stage.accepts_input or not stage.can_process() or stage.is_queued_for_deletion():
			continue
		if stage.is_visible_in_tree() and _passes_cull_mask(stage) and (next == null or _above(stage, next)):
			next = stage
	if owner == next:
		return
	var previous := owner
	owner = next
	if previous:
		previous._set_input_owner(false)
	# A focus_exited listener can close the new owner or open another page.
	if owner == next and next:
		next._set_input_owner(true)

static func _passes_cull_mask(item: CanvasItem) -> bool:
	var mask := item.get_viewport().canvas_cull_mask
	# Godot tests the viewport mask separately at each level of the canvas item tree.
	while item:
		if (item.visibility_layer & mask) == 0:
			return false
		item = _canvas_parent(item)
	return true

static func _above(a: Control, b: Control) -> bool:
	if a.get_canvas() != b.get_canvas():
		# Viewport::CanvasKey orders entire canvases by layer, sublayer, then RID.
		var layer_a := a.get_canvas_layer_node()
		var layer_b := b.get_canvas_layer_node()
		var order_a := layer_a.layer if layer_a else 0
		var order_b := layer_b.layer if layer_b else 0
		if order_a != order_b:
			return order_a > order_b
		var index_a := layer_a.get_index() if layer_a else 0
		var index_b := layer_b.get_index() if layer_b else 0
		if index_a != index_b:
			return index_a > index_b
		return a.get_canvas().get_id() > b.get_canvas().get_id()
	var z_a := _canvas_z(a)
	var z_b := _canvas_z(b)
	if z_a != z_b:
		return z_a > z_b
	var path_a := _canvas_path(a)
	var path_b := _canvas_path(b)
	# Top-level items and items separated by a plain Node are separate render roots.
	if path_a.back() != path_b.back():
		return path_a.back().is_greater_than(path_b.back())
	var common: CanvasItem
	while not path_a.is_empty() and not path_b.is_empty() and path_a.back() == path_b.back():
		common = path_a.pop_back()
		path_b.pop_back()
	if common.y_sort_enabled:
		# Nested Y-sorting items share their outermost sorting ancestor's coordinate system.
		var root := common
		var parent := _canvas_parent(root)
		while parent and parent.y_sort_enabled:
			root = parent
			parent = _canvas_parent(root)
		var y_a := _sort_y(a, path_a, root)
		var y_b := _sort_y(b, path_b, root)
		return a.is_greater_than(b) if is_equal_approx(y_a, y_b) else y_a > y_b
	# At their common parent the renderer visits behind branches, the parent, then front branches.
	if path_a.is_empty():
		return path_b.back().show_behind_parent
	if path_b.is_empty():
		return not path_a.back().show_behind_parent
	var branch_a: CanvasItem = path_a.back()
	var branch_b: CanvasItem = path_b.back()
	if branch_a.show_behind_parent != branch_b.show_behind_parent:
		return not branch_a.show_behind_parent
	return branch_a.get_index() > branch_b.get_index()

static func _sort_y(stage: Control, path: Array[CanvasItem], root: CanvasItem) -> float:
	var item: CanvasItem = stage
	for i in range(path.size() - 1, -1, -1):
		item = path[i]
		if not item.y_sort_enabled:
			break # This whole branch draws at the sort position of its first unsorted item.
	var snap := stage.get_viewport().snap_2d_transforms_to_pixel
	var transform := CanvasTransform.to_ancestor(item, root, snap)
	if item == stage and stage.y_sort_enabled and stage._canvas:
		# A binary page paints on the stage's first child RID, after viewport adaptation.
		var origin: Vector2 = stage._canvas._layout.origin
		if snap:
			origin = (origin + Vector2(0.5, 0.5)).floor()
		return (transform * origin).y
	return transform.origin.y

static func _canvas_z(item: CanvasItem) -> int:
	var parent := _canvas_parent(item)
	if not item.z_as_relative or not parent:
		return item.z_index
	return clampi(_canvas_z(parent) + item.z_index, RenderingServer.CANVAS_ITEM_Z_MIN, RenderingServer.CANVAS_ITEM_Z_MAX)

static func _canvas_path(item: CanvasItem) -> Array[CanvasItem]:
	var path: Array[CanvasItem] = []
	while item:
		path.append(item)
		item = _canvas_parent(item)
	return path

static func _canvas_parent(item: CanvasItem) -> CanvasItem:
	return null if item.top_level else item.get_parent() as CanvasItem
