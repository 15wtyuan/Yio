extends RefCounted

class Length extends RefCounted:
	enum Unit { PX, PERCENT, AUTO }

	var value: float:
		get: return _value
	var unit: Unit:
		get: return _unit
	var _value: float
	var _unit: Unit

	func _init(amount: float, length_unit: Unit) -> void:
		_value = amount
		_unit = length_unit

	static func px(amount: float) -> Length:
		return Length.new(amount, Unit.PX)

	static func pct(amount: float) -> Length:
		return Length.new(amount, Unit.PERCENT)

	static func auto() -> Length:
		return Length.new(0.0, Unit.AUTO)

	func _css() -> String:
		if unit == Unit.AUTO:
			return "auto"
		return str(value) + ("px" if unit == Unit.PX else "%")

class NodeStyle extends RefCounted:
	var _owner: WeakRef
	var _values: Dictionary = {}

	func _init(owner: RefCounted) -> void:
		_owner = weakref(owner)

	func set_var(name: String, value: Variant) -> bool:
		var node: RefCounted = _owner.get_ref()
		if not node or not node.is_live():
			return false
		if value is Length and value.unit == Length.Unit.AUTO:
			return false
		if not (value is Length or value is Color or value is float or value is int or value is String):
			return false
		var css: Variant = _as_css(value)
		return css != null and node._api().runtime.style_set_var(node._handle, name, css)

	func remove_var(name: String) -> bool:
		var node: RefCounted = _owner.get_ref()
		return node != null and node.is_live() and node._api().runtime.style_remove_var(node._handle, name)

	static func _as_css(value: Variant) -> Variant:
		if value is Length:
			return value._css() if is_finite(value.value) else null
		if value is Color:
			return "#" + value.to_html()
		if value is Vector4:
			return "%spx %spx %spx %spx" % [value.x, value.y, value.z, value.w] if value.is_finite() else null
		if value is float:
			return str(value) if is_finite(value) else null
		if value is int or value is String:
			return str(value)
		return null

	func _write(property: String, value: Variant) -> void:
		var node: RefCounted = _owner.get_ref()
		if not node or not node.is_live():
			return
		var css: Variant = "" if value == null else _as_css(value)
		if css == null or not node._api().runtime.style_set_property(node._handle, property, css):
			return
		if css.is_empty():
			_values.erase(property)
		else:
			_values[property] = value

	var width: Length:
		get: return _values.get("width")
		set(value): _write("width", value)

	var height: Length:
		get: return _values.get("height")
		set(value): _write("height", value)

	var min_width: Length:
		get: return _values.get("min-width")
		set(value): _write("min-width", value)

	var max_width: Length:
		get: return _values.get("max-width")
		set(value): _write("max-width", value)

	var min_height: Length:
		get: return _values.get("min-height")
		set(value): _write("min-height", value)

	var max_height: Length:
		get: return _values.get("max-height")
		set(value): _write("max-height", value)

	var left: Length:
		get: return _values.get("left")
		set(value): _write("left", value)

	var top: Length:
		get: return _values.get("top")
		set(value): _write("top", value)

	var right: Length:
		get: return _values.get("right")
		set(value): _write("right", value)

	var bottom: Length:
		get: return _values.get("bottom")
		set(value): _write("bottom", value)

	var gap: Length:
		get: return _values.get("gap")
		set(value): _write("gap", value)

	var padding: Variant:
		get: return _values.get("padding")
		set(value): _write("padding", value)

	var margin: Variant:
		get: return _values.get("margin")
		set(value): _write("margin", value)

	var border_width: Variant:
		get: return _values.get("border-width")
		set(value): _write("border-width", value)

	var display: String:
		get: return _values.get("display", "")
		set(value): _write("display", value)

	var flex_direction: String:
		get: return _values.get("flex-direction", "")
		set(value): _write("flex-direction", value)

	var flex_wrap: String:
		get: return _values.get("flex-wrap", "")
		set(value): _write("flex-wrap", value)

	var justify_content: String:
		get: return _values.get("justify-content", "")
		set(value): _write("justify-content", value)

	var align_items: String:
		get: return _values.get("align-items", "")
		set(value): _write("align-items", value)

	var overflow_x: String:
		get: return _values.get("overflow-x", "")
		set(value): _write("overflow-x", value)

	var overflow_y: String:
		get: return _values.get("overflow-y", "")
		set(value): _write("overflow-y", value)

	var position: String:
		get: return _values.get("position", "")
		set(value): _write("position", value)

	var background_color: Variant:
		get: return _values.get("background-color")
		set(value): _write("background-color", value)

	var text_color: Variant:
		get: return _values.get("color")
		set(value): _write("color", value)

	var yio_color: Variant:
		get: return _values.get("color")
		set(value): _write("color", value)

	var opacity: float:
		get: return _values.get("opacity", 0.0)
		set(value): _write("opacity", value)

	var z_index: int:
		get: return _values.get("z-index", 0)
		set(value): _write("z-index", value)

class NodeComputedStyle extends RefCounted:
	var _style: Dictionary

	func _init(snapshot: Dictionary) -> void:
		_style = snapshot

	var background: Variant:
		get: return _style.background
	var border: Variant:
		get: return _style.border
	var color: Color:
		get: return _style.color
	var display: String:
		get: return _style.display
	var flex_direction: String:
		get: return _style.flex_direction
	var overflow_x: String:
		get: return _style.overflow_x
	var overflow_y: String:
		get: return _style.overflow_y
	var opacity: float:
		get: return _style.opacity
	var font_size: float:
		get: return _style.font_size
	var font_weight: int:
		get: return _style.font_weight
	var text_align: String:
		get: return _style.text_align
	var line_height: float:
		get: return _style.line_height
	var letter_spacing: float:
		get: return _style.letter_spacing

class StyleRegistration extends RefCounted:
	var _owner: WeakRef
	var _id: int

	func _init(registry: RefCounted, id: int) -> void:
		_owner = weakref(registry)
		_id = id

	func dispose() -> bool:
		var api: RefCounted = _owner.get_ref() if _owner else null
		_owner = null
		return api != null and api.runtime != null and api.runtime.style_sheet_remove(_id)

class StyleSheet extends RefCounted:
	var _owner: WeakRef
	var last_error: Dictionary = {}

	func _init(registry: RefCounted) -> void:
		_owner = weakref(registry)

	func add(css: String) -> StyleRegistration:
		var api: RefCounted = _owner.get_ref()
		if not api or not api.runtime:
			return null
		var result: Dictionary = api.runtime.style_sheet_add(css)
		if result.has("id"):
			last_error = {}
			return StyleRegistration.new(api, result.id)
		last_error = result
		return null

	func clear() -> bool:
		var api: RefCounted = _owner.get_ref()
		return api != null and api.runtime != null and api.runtime.style_sheet_clear()
