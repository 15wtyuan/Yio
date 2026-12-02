extends RefCounted

signal released

var material: ShaderMaterial
var _view: SubViewport
var _slot: RefCounted
var _assets: RefCounted
var _key: String
var _fit_slot: bool

func attach(slot: RefCounted, shader: Shader, source: Texture2D) -> bool:
	_view = SubViewport.new()
	var id := _view.get_instance_id()
	if not slot._api().runtime.set_image_texture(slot._handle, id):
		_view.free()
		_view = null
		return false
	_slot = slot
	_assets = slot._api().assets
	_view.disable_3d = true
	_view.transparent_bg = true
	_view.world_2d = World2D.new()
	_view.render_target_update_mode = SubViewport.UPDATE_DISABLED
	_fit_slot = source == null
	var surface: Control
	if _fit_slot:
		surface = ColorRect.new()
		fit_slot()
	else:
		_view.size = Vector2i(source.get_size().ceil()).max(Vector2i(2, 2))
		var image := TextureRect.new()
		image.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
		image.texture = source
		surface = image
	_view.add_child(surface)
	surface.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	material = ShaderMaterial.new()
	material.shader = shader
	surface.material = material
	_key = "yio-texture://%d" % id
	_assets.shader_views[_key] = _view
	slot.released.connect(release)
	return true

func fit_slot() -> void:
	if _fit_slot and _slot.is_live():
		var size: Vector2 = _slot._api().runtime.image_layout_size(_slot._handle)
		_view.size = Vector2i(size.ceil()).max(Vector2i(2, 2))

func release() -> void:
	_release(true)

func _release(clear_slot: bool) -> void:
	if _view == null:
		return
	_slot.released.disconnect(release)
	if clear_slot and _slot.is_live():
		_slot._api().runtime.set_image_texture(_slot._handle, 0)
	_assets.shader_views.erase(_key)
	_assets.suspend_view(_view)
	_view.queue_free()
	_view = null
	_slot = null
	_assets = null
	material = null
	released.emit()
