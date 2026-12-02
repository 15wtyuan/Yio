extends RefCounted

enum Channel { OPACITY, TRANSLATE, SCALE, ROTATION, BG_COLOR, TEXT_COLOR,
	TRANSFORM, WIDTH, HEIGHT, FLEX_GROW, BOX_SHADOW }
enum Easing { LINEAR, QUAD_IN, QUAD_OUT, QUAD_IN_OUT, CUBIC_IN, CUBIC_OUT, CUBIC_IN_OUT,
	BACK_IN, BACK_OUT, BACK_IN_OUT, STEP_END, STEP_START, CUBIC_BEZIER,
	ELASTIC_IN, ELASTIC_OUT, ELASTIC_IN_OUT, BOUNCE_IN, BOUNCE_OUT, BOUNCE_IN_OUT }

class TweenShadow extends RefCounted:
	var offset: Vector2
	var blur: float
	var spread: float
	var color: Color
	var inset: bool

	func _init(shift: Vector2, radius: float, expansion: float, tint: Color, is_inset := false) -> void:
		offset = shift
		blur = radius
		spread = expansion
		color = tint
		inset = is_inset

class TweenBuilder extends RefCounted:
	var _owner: WeakRef
	var _channel: Channel
	var _start: PackedFloat32Array
	var _end: PackedFloat32Array
	var _options := {
		"ease": Easing.CUBIC_BEZIER, "points": Vector4(0.25, 0.1, 0.25, 1.0),
		"duration": 0.3, "delay": 0.0, "repeat": 0, "yoyo": false,
	}
	var _tag := 0
	var _completion: Callable

	func _init(owner: RefCounted, channel: Channel) -> void:
		_owner = weakref(owner)
		_channel = channel

	func from_values(values: Variant) -> TweenBuilder:
		_start = _pack_values(values)
		return self

	func to_values(values: Variant) -> TweenBuilder:
		_end = _pack_values(values)
		return self

	func from_px(value: float) -> TweenBuilder:
		return from_values([value, 0.0])

	func to_px(value: float) -> TweenBuilder:
		return to_values([value, 0.0])

	func from_pct(value: float) -> TweenBuilder:
		return from_values([value, 1.0])

	func to_pct(value: float) -> TweenBuilder:
		return to_values([value, 1.0])

	func from_vw(value: float) -> TweenBuilder:
		return from_values([value, 2.0])

	func to_vw(value: float) -> TweenBuilder:
		return to_values([value, 2.0])

	func from_shadow(shadows: Array[TweenShadow]) -> TweenBuilder:
		_start = _pack_shadows(shadows)
		return self

	func to_shadow(shadows: Array[TweenShadow]) -> TweenBuilder:
		_end = _pack_shadows(shadows)
		return self

	func duration(seconds: float) -> TweenBuilder:
		_options.duration = seconds
		return self

	func delay(seconds: float) -> TweenBuilder:
		_options.delay = seconds
		return self

	func ease(kind: Easing) -> TweenBuilder:
		_options.ease = kind
		return self

	func ease_bezier(x1: float, y1: float, x2: float, y2: float) -> TweenBuilder:
		_options.ease = Easing.CUBIC_BEZIER
		_options.points = Vector4(x1, y1, x2, y2)
		return self

	func repeat(extra_repeats: int, yoyo: bool) -> TweenBuilder:
		_options.repeat = extra_repeats
		_options.yoyo = yoyo
		return self

	func tag(user_tag: int) -> TweenBuilder:
		_tag = user_tag
		return self

	func on_complete(callback: Callable) -> TweenBuilder:
		_completion = callback
		return self

	func start() -> bool:
		var node: RefCounted = _owner.get_ref()
		if not node or not node.is_live() or _tag < 0 or _tag > 0xffffffff:
			return false
		var ticket: int = node._api()._next_tween_ticket()
		if not node._api().runtime.start_tween(node._handle, _channel, _options, _start, _end, ticket):
			return false
		node._tween_jobs[_channel] = {"ticket": ticket, "tag": _tag if _tag != 0 else (ticket if _completion.is_valid() else 0),
			"callback": _completion}
		return true

	static func _pack_values(values: Variant) -> PackedFloat32Array:
		if values is PackedFloat32Array:
			return values
		if values is float or values is int:
			return PackedFloat32Array([values])
		if values is Vector2:
			return PackedFloat32Array([values.x, values.y])
		if values is Color:
			return PackedFloat32Array([values.r, values.g, values.b, values.a])
		if values is Array:
			var packed := PackedFloat32Array()
			for component in values:
				if not (component is float or component is int):
					return PackedFloat32Array([NAN])
				packed.append(component)
			return packed
		return PackedFloat32Array([NAN])

	static func _pack_shadows(shadows: Array[TweenShadow]) -> PackedFloat32Array:
		var packed := PackedFloat32Array()
		for shadow in shadows:
			if shadow == null:
				return PackedFloat32Array()
			packed.append_array(PackedFloat32Array([shadow.offset.x, shadow.offset.y,
				shadow.spread, shadow.blur, shadow.color.r, shadow.color.g, shadow.color.b,
				shadow.color.a, float(shadow.inset)]))
		return packed
