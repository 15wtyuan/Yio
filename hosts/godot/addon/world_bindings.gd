extends RefCounted

const SlotTexture := preload("res://addons/yio/slot_texture.gd")

class NativeScene extends SlotTexture:
	var content: Node3D
	var _installed := false

	func prepare(slot: RefCounted) -> bool:
		if not _attach_view(slot):
			return false
		_view.own_world_3d = true
		_view.gui_disable_input = true
		fit_slot()
		return true

	func adopt(scene: Node3D) -> bool:
		if scene.is_queued_for_deletion() or scene.get_parent() != null:
			return false
		var view := _view
		view.add_child(scene)
		# The project's tree-entry callbacks may retire this viewport before add_child returns.
		if not is_instance_valid(scene) or scene.get_parent() != view:
			return false
		if _view != view or view.is_queued_for_deletion():
			view.remove_child(scene)
			return false
		content = scene
		_installed = true
		return true

	func check_content() -> void:
		if _installed and _view and (not is_instance_valid(content) or content.is_queued_for_deletion() or content.get_parent() != _view):
			release()

	func _release(clear_slot: bool) -> void:
		content = null
		super._release(clear_slot)

class Binding extends RefCounted:
	signal released
	var slot: RefCounted
	var target: Node3D

	func _init(element: RefCounted, anchor: Node3D) -> void:
		slot = element
		target = anchor
		slot.released.connect(release)

	func update(_stage: Control) -> void:
		pass

	func release() -> void:
		if slot:
			slot.released.disconnect(release)
			slot = null
			target = null
			released.emit()

	static func alive(node) -> bool:
		return is_instance_valid(node) and not node.is_queued_for_deletion() and node.is_inside_tree()

class Follow extends Binding:
	var camera: Camera3D
	var offset: Vector2

	func update(stage: Control) -> void:
		if not slot:
			return
		if not alive(target) or not alive(camera) or camera.get_viewport() != stage.get_viewport():
			release()
			return
		var visible := camera.is_position_in_frustum(target.global_position)
		var origin := Vector2(-100000, -100000)
		if visible:
			var point := camera.unproject_position(target.global_position) + offset
			visible = camera.get_viewport().get_visible_rect().has_point(point)
			if visible:
				origin = stage.viewport_to_design(point)
		slot._api().runtime.project_origin(slot._handle, origin, visible)

	func release() -> void:
		if slot and slot.is_live():
			slot._api().runtime.clear_projected_origin(slot._handle)
		camera = null
		super.release()

class Billboard extends Binding:
	var canvas: RefCounted
	var mount: int
	var view: SubViewport
	var sprite: Sprite3D

	func attach(stage: Control, runtime_canvas: RefCounted, id: int, pixel_size: float) -> void:
		canvas = runtime_canvas
		mount = id
		view = SubViewport.new()
		view.transparent_bg = true
		view.disable_3d = true
		view.gui_disable_input = true
		view.world_2d = World2D.new()
		view.render_target_update_mode = SubViewport.UPDATE_ALWAYS
		fit_slot()
		canvas.mounts[id] = view
		stage.add_child(view)
		if not slot:
			return
		if not alive(target):
			release()
			return
		sprite = Sprite3D.new()
		sprite.texture = view.get_texture()
		sprite.pixel_size = pixel_size
		sprite.billboard = BaseMaterial3D.BILLBOARD_ENABLED
		sprite.texture_filter = BaseMaterial3D.TEXTURE_FILTER_NEAREST
		target.add_child(sprite)

	func update(_stage: Control) -> void:
		if slot and (not alive(target) or not alive(sprite)):
			release()

	func fit_slot() -> void:
		if slot and slot.is_live():
			var extent: Vector2 = slot._api().runtime.image_layout_size(slot._handle)
			view.size = Vector2i(extent.ceil()).max(Vector2i(2, 2))

	func release() -> void:
		if slot and slot.is_live():
			slot._api().runtime.set_world_mount(slot._handle, 0)
		if canvas:
			canvas.mounts.erase(mount)
			canvas = null
		if is_instance_valid(sprite):
			sprite.hide()
			sprite.queue_free()
			sprite = null
		if is_instance_valid(view):
			view.render_target_update_mode = SubViewport.UPDATE_DISABLED
			view.queue_free()
			view = null
		super.release()
