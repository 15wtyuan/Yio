extends RefCounted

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
		if stage._document and stage.accepts_input and stage.is_visible_in_tree() and stage.can_process() and not stage.is_queued_for_deletion():
			if next == null or _above(stage, next):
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

static func _above(a: Control, b: Control) -> bool:
	var layer_a := a.get_canvas_layer_node()
	var layer_b := b.get_canvas_layer_node()
	var order_a := layer_a.layer if layer_a else 0
	var order_b := layer_b.layer if layer_b else 0
	if order_a != order_b:
		return order_a > order_b
	var z_a := _canvas_z(a)
	var z_b := _canvas_z(b)
	return z_a > z_b if z_a != z_b else a.is_greater_than(b)

static func _canvas_z(item: CanvasItem) -> int:
	var z := item.z_index
	while item.z_as_relative and not item.top_level:
		item = item.get_parent() as CanvasItem
		if not item:
			break
		z += item.z_index
	return z
