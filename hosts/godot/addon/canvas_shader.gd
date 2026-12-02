extends "res://addons/yio/slot_texture.gd"

var material: ShaderMaterial

func attach(slot: RefCounted, shader: Shader, source: Texture2D) -> bool:
	if not _attach_view(slot):
		return false
	_view.disable_3d = true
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
	return true

func _release(clear_slot: bool) -> void:
	material = null
	super._release(clear_slot)
