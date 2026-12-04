extends RefCounted

enum ScrollBehavior { INSTANT, SMOOTH }
# The native runtime returns these CursorIntent discriminants across the extension boundary.
enum CursorIntent { ARROW = 0, HAND = 1, HIDDEN = 2 }

const Styles := preload("res://addons/yio/styles.gd")
const Length := Styles.Length
const NodeStyle := Styles.NodeStyle
const NodeComputedStyle := Styles.NodeComputedStyle
const StyleSheet := Styles.StyleSheet
const StyleRegistration := Styles.StyleRegistration
const Tweens := preload("res://addons/yio/tween.gd")
const TweenBuilder := Tweens.TweenBuilder
const TweenShadow := Tweens.TweenShadow
const TweenChannel := Tweens.Channel
const EaseKind := Tweens.Easing
const Events := preload("res://addons/yio/events.gd")
const EventSubscription := Events.EventSubscription
const RoutedEvent := Events.RoutedEvent

## One registry per installed binary page. A node's native handle is local to this registry.
class Element:
	extends RefCounted
	signal scrolled(position: Vector2, delta: Vector2)
	signal page_changed(index: int)
	signal released
	signal pointer_event(gesture: String, target: Element, position: Vector2, contact: int, button: int)
	signal key_event(pressed: bool, code: int, modifiers: int)
	signal focus_changed(focused: bool)
	signal click(position: Vector2, contact: int, button: int)
	signal focus_in
	signal focus_out
	signal key_down(code: int, modifiers: int)
	signal key_up(code: int, modifiers: int)
	signal down(position: Vector2, contact: int, button: int)
	signal up(position: Vector2, contact: int, button: int)
	signal move(position: Vector2, contact: int, button: int)
	signal roll_over(position: Vector2, contact: int, button: int)
	signal roll_out(position: Vector2, contact: int, button: int)
	signal drag_start(position: Vector2, contact: int, button: int)
	signal drag_move(position: Vector2, contact: int, button: int)
	signal drag_end(position: Vector2, contact: int, button: int)
	signal long_press(position: Vector2, contact: int, button: int)
	signal scroll_changed(position: Vector2, delta: Vector2)
	signal tween_complete(property: String, tag: int)
	signal transition_end(property: String)
	signal transition_snap(property: String)
	signal animation_start(name: String)
	signal animation_iteration(name: String, count: int)
	signal animation_end(name: String)
	signal animation_key(name: String, progress: float)
	signal animation_hook(name: String, hook_name: String)

	var focused: bool:
		get:
			return is_live() and _api().runtime.focused_handle() == _handle

	func focus() -> void:
		if is_live():
			_api().stage._focus_node(self)

	func blur() -> void:
		if is_live():
			_api().runtime.request_node_focus(-1)

	func set_pointer_capture(contact: int) -> void:
		if is_live(): _api().runtime.set_pointer_capture(_handle, contact)

	func cancel_click(contact: int) -> void:
		if is_live():
			_api().cancel_click(contact)

	var disabled: bool:
		get:
			return bool(_control_get(&"disabled", false))
		set(value):
			_control_set(&"disabled", value)

	var focusable: bool:
		get:
			return is_live() and _api().runtime.node_focusable(_handle)
		set(value):
			if is_live():
				_api().runtime.set_node_focusable(_handle, value)

	var touchable: bool:
		get:
			return is_live() and _api().runtime.node_touchable(_handle)
		set(value):
			if is_live():
				_api().runtime.set_node_touchable(_handle, value)

	var draggable: bool:
		get:
			return is_live() and _api().runtime.node_draggable(_handle)
		set(value):
			if is_live():
				_api().runtime.set_node_draggable(_handle, value)

	var _owner: WeakRef
	var _handle: int
	var _mounted := false
	var _style: NodeStyle
	var _tween_jobs: Dictionary[int, Dictionary] = {}

	func _api() -> RefCounted:
		return _owner.get_ref() if _owner else null

	func is_live() -> bool:
		var api := _api()
		return api != null and api.runtime != null and api.runtime.node_type(_handle) != ""

	func _shares_page_with(other: Element) -> bool:
		return other != null and _api() == other._api() and is_live() and other.is_live()

	func find(id: String) -> Element:
		var api := _api()
		return api.wrap_node(api.runtime.find_descendant(_handle, id)) if is_live() else null

	## The SDK distinguishes TextNode from TextElement even though both expose UI.Text here.
	func node_kind_code() -> int:
		return _api().runtime.node_kind_code(_handle) if is_live() else -1

	func query(selector: Variant = Element) -> Array[Element]:
		var result: Array[Element] = []
		if not is_live():
			return result
		var text_selector := ""
		if selector is String:
			text_selector = selector.strip_edges()
			if text_selector.is_empty() or text_selector == ".":
				return result
		elif not selector is Script:
			return result
		var api := _api()
		for handle: int in api.runtime.query_descendants(_handle, text_selector):
			var node: Element = api.wrap_node(handle)
			if node and (selector is String or is_instance_of(node, selector)):
				result.append(node)
		return result

	func try_get(id: String, wrapper: Script = null) -> Element:
		var node := find(id)
		return node if node and (wrapper == null or is_instance_of(node, wrapper)) else null

	func require_node(id: String, wrapper: Script = null) -> Element:
		var node := try_get(id, wrapper)
		if node == null:
			push_error("Yio: required descendant %s is missing or has the wrong type" % id)
		return node

	func _control_get(property: StringName, fallback: Variant = null) -> Variant:
		if not is_live():
			return fallback
		var value: Variant = _api().runtime.control_get(_handle, String(property))
		return fallback if value == null else value

	func _control_set(property: StringName, value: Variant) -> bool:
		return is_live() and _api().runtime.control_set(_handle, String(property), value)

	func play(name: String, duration_seconds := 1.0) -> AnimationHandle:
		if not is_live():
			return null
		var key: int = _api().runtime.animation_play(_handle, name, duration_seconds)
		return _api().wrap_animation(key, _handle) if key >= 0 else null

	func tween(channel: TweenChannel) -> TweenBuilder:
		return TweenBuilder.new(self, channel) if is_live() else null

	func start_tween_raw(channel: int, options: Dictionary, start: PackedFloat32Array, end: PackedFloat32Array, user_tag: int, completion: Callable) -> bool:
		if not is_live() or user_tag < 0 or user_tag > 0xffffffff:
			return false
		var ticket: int = _api()._next_tween_ticket()
		if not _api().runtime.start_tween(_handle, channel, options, start, end, ticket):
			return false
		_tween_jobs[channel] = {"ticket": ticket, "tag": user_tag if user_tag != 0 else (ticket if completion.is_valid() else 0),
			"callback": completion}
		return true

	func _complete_tween(event: Dictionary) -> void:
		var tag: int = event.tag
		var callback := Callable()
		if tag != 0:
			var job: Dictionary = _tween_jobs.get(event.channel, {})
			if job.get("ticket") != tag:
				return
			_tween_jobs.erase(event.channel)
			tag = job.tag
			callback = job.callback
		tween_complete.emit(event.property, tag)
		if is_live():
			transition_end.emit(event.property)
		if is_live() and callback.is_valid():
			callback.call(self)

	func on_update(callback: Callable) -> UpdateSubscription:
		return _api().subscribe_update(_handle, callback) if is_live() else null

	func on(event_name: StringName, callback: Callable, use_capture := false, once := false) -> EventSubscription:
		return _api().events.subscribe(_handle, event_name, callback, use_capture, once) if is_live() else null

	var rect: Rect2:
		get:
			return _api().runtime.node_rect(_handle) if is_live() else Rect2()

	var id: String:
		get:
			return _api().runtime.node_id(_handle) if is_live() else ""

	var is_lookup_scope: bool:
		get:
			return is_live() and _api().runtime.node_is_lookup_scope(_handle)

	func cursor_rect() -> Rect2:
		return _api().runtime.editor_caret(_handle) if is_live() else Rect2()

	func style_set_property(property: String, css: String) -> bool:
		return is_live() and _api().runtime.style_set_property(_handle, property, css)

	func get_template(name: String) -> UITemplate:
		var api := _api()
		if not is_live():
			return null
		var source: int = api.runtime.template_source(_handle, name)
		return UITemplate.new(api, name, source) if source >= 0 else null

	func child_elements() -> Array:
		if not is_live():
			return []
		var api := _api()
		var result: Array = []
		for handle: int in api.runtime.child_handles(_handle):
			var child: Element = api.wrap_node(handle)
			if child:
				result.append(child)
		return result

	func raw_child_count() -> int:
		return int(_api().runtime.child_count(_handle)) if is_live() else 0

	func raw_child_at(index: int) -> Element:
		if not is_live():
			return null
		var handle: int = _api().runtime.child_at(_handle, index)
		return _api().wrap_node(handle) if handle >= 0 else null

	func raw_child_index(child: Element) -> int:
		return int(_api().runtime.child_index(_handle, child._handle)) if _shares_page_with(child) else -1

	func raw_add_child(child: Element) -> bool:
		return _shares_page_with(child) and _api().runtime.attach_child(_handle, child._handle, -1)

	func raw_insert_child(child: Element, index: int) -> bool:
		return _shares_page_with(child) and _api().runtime.attach_child(_handle, child._handle, index)

	func raw_remove_child(child: Element) -> bool:
		return _shares_page_with(child) and _api().runtime.remove_from_parent(child._handle)

	func raw_set_child_index(child: Element, index: int) -> bool:
		return _shares_page_with(child) and _api().runtime.set_child_index(_handle, child._handle, index)

	func raw_swap_children(first: Element, second: Element) -> bool:
		return _shares_page_with(first) and _shares_page_with(second) and _api().runtime.swap_children(_handle, first._handle, second._handle)

	func raw_restart_animations() -> bool:
		return is_live() and _api().runtime.restart_animations(_handle)

	var parent: Element:
		get:
			if not is_live(): return null
			var handle: int = _api().runtime.parent_handle(_handle)
			return _api().wrap_node(handle) if handle >= 0 else null

	var context: Control:
		get: return _api().stage if is_live() else null

	var is_disposed: bool:
		get: return not is_live()

	var classes: ClassList:
		get: return ClassList.new(self)

	var style: NodeStyle:
		get:
			if not is_live():
				return null
			if _style == null:
				_style = NodeStyle.new(self)
			return _style

	var computed: NodeComputedStyle:
		get: return NodeComputedStyle.new(_api().runtime.computed_style(_handle)) if is_live() else null

	var geometry: NodeGeometry:
		get: return NodeGeometry.new(self)

	var transform: NodeTransform:
		get: return NodeTransform.new(self)

	var scroll_position: Vector2:
		get:
			return _api().runtime.scroll_position(_handle) if is_live() else Vector2.ZERO

	var page_index: int:
		get:
			return _api().runtime.page_index(_handle) if is_live() else -1

	func scroll_to(position: Vector2, behavior: ScrollBehavior = ScrollBehavior.SMOOTH) -> bool:
		return is_live() and _api().runtime.scroll_to(_handle, position, behavior == ScrollBehavior.SMOOTH)

	func scroll_to_page(index: int, behavior: Variant = ScrollBehavior.SMOOTH) -> void:
		if is_live():
			var animated: bool = behavior if behavior is bool else behavior == ScrollBehavior.SMOOTH
			_api().runtime.scroll_to_page(_handle, index, animated)

	func has_class(css_class: String) -> bool:
		return is_live() and _api().runtime.has_node_class(_handle, css_class)

	func set_image(src: String) -> bool:
		return is_live() and _api().runtime.set_image(_handle, src)

	func set_class(css_class: String, enabled: bool) -> bool:
		return is_live() and _api().runtime.toggle_node_class(_handle, css_class, enabled)

	func replace_class(old_class: String, new_class: String) -> bool:
		return is_live() and _api().runtime.replace_node_class(_handle, old_class, new_class)

	func mount(template: String) -> Element:
		if not is_live():
			return null
		var api := _api()
		var instance: Element = api.wrap_node(api.runtime.mount_template(_handle, template))
		if instance:
			instance._mounted = true
			api.assets.prepare_subtree(api.runtime, instance._handle)
		return instance

	func unmount() -> bool:
		if not _mounted or not is_live():
			return false
		var api := _api()
		api.runtime.remove_subtree(_handle)
		api.retire_removed()
		return true

	func remove_from_parent() -> bool:
		return is_live() and _api().runtime.remove_from_parent(_handle)

	func dispose() -> void:
		if is_live():
			var api := _api()
			api.runtime.remove_subtree(_handle)
			api.retire_removed()

	func _write_text(value: String) -> void:
		if is_live():
			var api := _api()
			if api.runtime.write_text(_handle, value):
				api.assets.prepare_text(api.runtime, value)
				api.retire_removed()

	func _release() -> void:
		_tween_jobs.clear()
		var api := _api()
		if api:
			api.retire_animations(_handle)
			api.retire_node_updates(_handle)
			api.events.retire(_handle)
		_owner = null
		released.emit()
		# Drop bound Callables too, including closures retaining other page objects.
		for entry: Dictionary in get_signal_list():
			for connection: Dictionary in get_signal_connection_list(entry.name):
				disconnect(entry.name, connection.callable)

class Text extends Element:
	var text: String:
		get:
			return _api().runtime.read_text(_handle) if is_live() else ""
		set(value): _write_text(value)

class YioContainer extends Element:
	var child_count: int:
		get: return int(_api().runtime.child_count(_handle)) if is_live() else 0

	func child_at(index: int) -> Element:
		return _api().wrap_node(_api().runtime.child_at(_handle, index)) if is_live() else null

	var children: Array[Element]:
		get:
			var result: Array[Element] = []
			if is_live():
				for handle: int in _api().runtime.child_handles(_handle):
					result.append(_api().wrap_node(handle))
			return result

	var text_content: String:
		get: return _api().runtime.read_text(_handle) if is_live() else ""
		set(value): _write_text(value)

	func restart_animations() -> bool:
		return is_live() and _api().runtime.restart_animations(_handle)

	func get_child_index(child: Element) -> int:
		return _api().runtime.child_index(_handle, child._handle) if _shares_page_with(child) else -1

	func add_child(child: Element) -> bool:
		return insert_child(child, -1)

	func insert_child(child: Element, index: int) -> bool:
		return _shares_page_with(child) and _api().runtime.attach_child(_handle, child._handle, index)

	func remove_child(child: Element) -> bool:
		return get_child_index(child) >= 0 and _api().runtime.remove_from_parent(child._handle)

	func set_child_index(child: Element, index: int) -> bool:
		return _shares_page_with(child) and _api().runtime.set_child_index(_handle, child._handle, index)

	func swap_children(first: Element, second: Element) -> bool:
		return _shares_page_with(first) and _shares_page_with(second) and _api().runtime.swap_children(_handle, first._handle, second._handle)

	func swap_children_at(first: int, second: int) -> bool:
		var a := child_at(first)
		var b := child_at(second)
		return swap_children(a, b)

class AbsolutePanel extends YioContainer:
	pass

class ActionButton extends YioContainer:
	signal clicked

class NodeGeometry extends RefCounted:
	var _owner: WeakRef

	func _init(node: Element) -> void:
		_owner = weakref(node)

	var layout_rect: Rect2:
		get:
			var node: Element = _owner.get_ref()
			return node._api().runtime.layout_rect(node._handle) if node and node.is_live() else Rect2()

	var world_rect: Rect2:
		get:
			var node: Element = _owner.get_ref()
			return node.rect if node and node.is_live() else Rect2()

	func _matrix() -> Transform2D:
		var node: Element = _owner.get_ref()
		return node._api().runtime.world_transform(node._handle) if node and node.is_live() else Transform2D.IDENTITY

	func world_matrix() -> Transform2D:
		return _matrix()

	func local_to_global(value: Variant) -> Variant:
		return _matrix() * value if value is Vector2 or value is Rect2 else null

	func global_to_local(value: Variant) -> Variant:
		if not (value is Vector2 or value is Rect2):
			return null
		var matrix := _matrix()
		return value if absf(matrix.determinant()) < 1.0e-12 else matrix.affine_inverse() * value

class NodeTransform extends RefCounted:
	var _owner: WeakRef

	func _init(node: Element) -> void:
		_owner = weakref(node)

	func _read() -> Dictionary:
		var node: Element = _owner.get_ref()
		return node._api().runtime.read_transform(node._handle) if node and node.is_live() else {}

	func _write(field: String, value: Variant) -> void:
		var node: Element = _owner.get_ref()
		if node and node.is_live():
			var values := _read()
			values[field] = value
			node._api().runtime.write_transform(node._handle, values.position, values.scale, values.rotation, values.origin)

	var position: Vector2:
		get: return _read().get("position", Vector2.ZERO)
		set(value): _write("position", value)
	var rotation: float:
		get: return _read().get("rotation", 0.0)
		set(value): _write("rotation", value)
	var origin: Vector2:
		get: return _read().get("origin", Vector2.ZERO)
		set(value): _write("origin", value)
	var scale: Vector2:
		get: return _read().get("scale", Vector2.ONE)
		set(value): _write("scale", value)

class TextMetrics extends RefCounted:
	var w: float
	var h: float
	var line_count: int

	func _init(measurement: Dictionary) -> void:
		w = measurement.w
		h = measurement.h
		line_count = measurement.line_count

class UITemplate extends RefCounted:
	var name: String:
		get: return _name
	var is_scene_subtree: bool:
		get: return _source >= 0
	var source_handle: int:
		get: return _source
	var _owner: WeakRef
	var _name: String
	var _source: int
	var _package: String

	func _init(api: RefCounted, template: String, source: int = -1, package: String = "") -> void:
		_owner = weakref(api)
		_name = template
		_source = source
		_package = package

	func instantiate() -> YioContainer:
		var api: RefCounted = _owner.get_ref()
		if not api or not api.runtime:
			return null
		var handle: int = api.runtime.clone_template(_source) if _source >= 0 else api.runtime.instantiate_template(_package, _name)
		if handle < 0:
			return null
		var root := api.wrap_node(handle) as YioContainer
		if not root:
			api.runtime.remove_subtree(handle)
			api.retire_removed()
			return null
		api.assets.prepare_subtree(api.runtime, handle)
		return root

class UIPackage extends RefCounted:
	var name: String:
		get: return _name
	var _owner: WeakRef
	var _name: String

	func _init(api: RefCounted, package: String) -> void:
		_owner = weakref(api)
		_name = package

	func get_template(path: String) -> UITemplate:
		var api: RefCounted = _owner.get_ref()
		if api and api.runtime and api.runtime.package_has_template(_name, path):
			return UITemplate.new(api, path, -1, _name)
		return null

	func instantiate(path: String) -> YioContainer:
		var template := get_template(path)
		return template.instantiate() if template else null

class ClassList extends RefCounted:
	var _owner: WeakRef

	func _init(owner: Element) -> void:
		_owner = weakref(owner)

	func contains(css_class: String) -> bool:
		var owner: Element = _owner.get_ref() if _owner else null
		return owner != null and owner.has_class(css_class)

	func add(css_class: String) -> bool:
		var owner: Element = _owner.get_ref() if _owner else null
		return owner != null and owner.set_class(css_class, true)

	func remove(css_class: String) -> bool:
		var owner: Element = _owner.get_ref() if _owner else null
		return owner != null and owner.set_class(css_class, false)

	func set_enabled(css_class: String, enabled: bool) -> bool:
		return add(css_class) if enabled else remove(css_class)

	func toggle(css_class: String) -> bool:
		return set_enabled(css_class, not contains(css_class))

	func replace(old_class: String, new_class: String) -> bool:
		var owner: Element = _owner.get_ref() if _owner else null
		return owner != null and owner.replace_class(old_class, new_class)

class Slot extends YioContainer:
	pass

class CustomElement extends YioContainer:
	var tag: String:
		get: return String(_control_get(&"tag", ""))

class YioImage extends Element:
	var src: String:
		get: return _api().runtime.image_src(_handle) if is_live() else ""
		set(value): set_image(value)

	func set_src(value: String) -> bool:
		return set_image(value)

class Link extends YioContainer:
	signal clicked
	var href: String:
		get:
			return _api().runtime.link_href(_handle) if is_live() else ""

class YioSlider extends Element:
	signal value_changed(value: float)
	signal change_committed(value: float)
	var value: float:
		get: return float(_control_get(&"value", 0.0))
		set(v): _control_set(&"value", v)
	var min_value: float:
		get: return float(_control_get(&"min", 0.0))
		set(v): _control_set(&"min", v)
	var max_value: float:
		get: return float(_control_get(&"max", 100.0))
		set(v): _control_set(&"max", v)
	var step: float:
		get: return float(_control_get(&"step", 1.0))
		set(v): _control_set(&"step", v)

class Toggle extends Element:
	signal checked_changed(checked: bool)
	var is_checked: bool:
		get: return bool(_control_get(&"checked", false))
		set(v): _control_set(&"checked", v)

class RadioButton extends Toggle:
	var name: String:
		get: return String(_control_get(&"name", ""))

class YioProgressBar extends Element:
	var _progress_tween: UpdateSubscription
	var _progress_start: float
	var _progress_goal: float
	var _progress_elapsed: float
	var _progress_duration: float

	var value: float:
		get: return _progress_goal if _progress_tween and is_live() else float(_control_get(&"value", 0.0))
		set(v):
			_stop_progress()
			_control_set(&"value", v)
	var min_value: float:
		get: return float(_control_get(&"min", 0.0))
		set(v): _control_set(&"min", v)
	var max_value: float:
		get: return float(_control_get(&"max", 100.0))
		set(v): _control_set(&"max", v)
	var is_indeterminate: bool:
		get: return bool(_control_get(&"indeterminate", false))
		set(v): _control_set(&"indeterminate", v)

	func animate_value(target: float, duration_seconds := 0.4) -> void:
		if not is_live() or not is_finite(target) or not is_finite(duration_seconds):
			return
		if duration_seconds <= 0.0:
			value = target
			return
		_progress_start = float(_control_get(&"value", 0.0))
		_progress_goal = clampf(target, min_value, max_value)
		_progress_elapsed = 0.0
		_progress_duration = duration_seconds
		if _progress_tween == null:
			_progress_tween = on_update(_advance_progress)

	func _advance_progress(delta: float) -> void:
		_progress_elapsed += delta
		var time := minf(_progress_elapsed / _progress_duration, 1.0)
		_control_set(&"value", lerpf(_progress_start, _progress_goal, 1.0 - pow(1.0 - time, 3.0)))
		if time >= 1.0:
			_stop_progress()

	func _stop_progress() -> void:
		if _progress_tween:
			_progress_tween.dispose()
			_progress_tween = null

	func _release() -> void:
		_stop_progress()
		super._release()

class Dropdown extends Element:
	signal selection_changed(index: int, value: String)
	var is_open: bool:
		get: return bool(_control_get(&"open", false))
		set(v): _control_set(&"open", v)
	var selected_index: int:
		get: return int(_control_get(&"selected_index", 0))
		set(v): _control_set(&"selected_index", v)
	var selected_value: String:
		get: return String(_control_get(&"selected_value", ""))
	func selected_value_or_null() -> Variant:
		return _control_get(&"selected_value", null)

class OptionItem extends YioContainer:
	var value: String:
		get: return String(_control_get(&"option_value", ""))
	var index: int:
		get: return int(_control_get(&"option_index", -1))
	var selected: bool:
		get: return bool(_control_get(&"selected", false))

class TabList extends YioContainer:
	signal selection_changed(index: int)
	var selected_index: int:
		get: return int(_control_get(&"selected_index", 0))
		set(v): _control_set(&"selected_index", v)
	var manual_activation: bool:
		get: return bool(_control_get(&"manual_activation", false))
		set(v): _control_set(&"manual_activation", v)

class Tab extends YioContainer:
	var selected: bool:
		get: return bool(_control_get(&"selected", false))


class YioTree extends YioContainer:
	signal selection_changed(item: YioTreeItem)
	var selected_item: YioTreeItem:
		get:
			var handle := int(_control_get(&"selected", -1))
			return _api().wrap_node(handle) as YioTreeItem if handle >= 0 else null
		set(item): set_selected_item(item)

	func set_selected_item(item: YioTreeItem) -> bool:
		if not is_live() or (item != null and not _shares_page_with(item)):
			return false
		return _control_set(&"selected", item._handle if item else -1)

	func expand_all() -> void:
		if is_live(): _api().runtime.set_tree_expanded(_handle, true)

	func collapse_all() -> void:
		if is_live(): _api().runtime.set_tree_expanded(_handle, false)

class YioTreeItem extends YioContainer:
	signal expanded_changed(expanded: bool)
	var is_branch: bool:
		get: return bool(_control_get(&"is_branch", false))
	var expanded: bool:
		get: return bool(_control_get(&"expanded", false))
		set(v): _control_set(&"expanded", v)
	var selected: bool:
		get: return bool(_control_get(&"selected", false))
	var level: int:
		get: return int(_control_get(&"level", 0))

	func select() -> bool:
		return is_live() and _api().runtime.select_tree_item(_handle)

class NumberField extends Element:
	signal value_changed(value: float)
	var editor_text: String:
		get: return _api().runtime.editor_value(_handle) if is_live() else ""
	var min_value: float:
		get: return float(_control_get(&"min", 0.0))
		set(v): _control_set(&"min", v)
	var max_value: float:
		get: return float(_control_get(&"max", 100.0))
		set(v): _control_set(&"max", v)
	var step: float:
		get: return float(_control_get(&"step", 1.0))
		set(v): _control_set(&"step", v)
	var read_only: bool:
		get: return bool(_control_get(&"readonly", false))
		set(v): _control_set(&"readonly", v)
	var placeholder: String:
		get: return String(_control_get(&"placeholder", ""))
		set(v): _control_set(&"placeholder", v)
	var max_length: int:
		get: return int(_control_get(&"max_length", 0))
		set(v): _control_set(&"max_length", v)
	var value: float:
		get:
			return _api().runtime.number_value(_handle) if is_live() else NAN
		set(number):
			if is_live():
				_api().runtime.write_number(_handle, number)

class TextField extends Element:
	signal value_changed(value: String)
	signal submitted(value: String)
	var read_only: bool:
		get: return bool(_control_get(&"readonly", false))
		set(v): _control_set(&"readonly", v)
	var placeholder: String:
		get: return String(_control_get(&"placeholder", ""))
		set(v): _control_set(&"placeholder", v)
	var max_length: int:
		get: return int(_control_get(&"max_length", 0))
		set(v): _control_set(&"max_length", v)

	var value: String:
		get:
			return _api().runtime.editor_value(_handle) if is_live() else ""
		set(text):
			if is_live() and _api().runtime.write_editor_value(_handle, text):
				_api().assets.prepare_text(_api().runtime, text)

	## UTF-8 byte offsets (anchor, caret), preserving selection direction.
	var selection: Vector2i:
		get:
			return _api().runtime.editor_selection(_handle) if is_live() else Vector2i.ZERO
		set(range_bytes):
			if is_live():
				_api().runtime.write_selection(_handle, range_bytes)

	var composition: String:
		get:
			return _api().runtime.editor_composition(_handle) if is_live() else ""

class TextArea extends TextField:
	pass

class ListItem extends YioContainer:
	signal clicked
	var index: int:
		get:
			return _api().runtime.row_index(_handle) if is_live() else -1

class ListView extends Element:
	signal bind_item(row: ListItem, index: int)
	var _item_template: UITemplate
	var _template_selector: Callable
	var _template_version := 0

	var item_template: UITemplate:
		get: return _item_template
		set(value):
			if not is_live():
				return
			if value == null or (value._owner.get_ref() == _api() and value._source >= 0 and _api().runtime.list_set_template(_handle, value._source)):
				_item_template = value
				_template_version += 1

	var template_selector: Callable:
		get: return _template_selector
		set(value):
			if not is_live():
				return
			var previous := _template_selector
			_template_selector = value
			_template_version += 1
			var version := _template_version
			if item_count > 0 and not _apply_templates(0, _select_templates(0, item_count)):
				if is_live() and version == _template_version:
					_template_selector = previous

	var item_exit_class: String:
		get: return _api().runtime.list_exit_class(_handle) if is_live() else ""
		set(value): set_item_exit_class(value)

	func set_item_exit_class(value: String) -> bool:
		return is_live() and _api().runtime.list_set_exit_class(_handle, value)

	var child_count: int:
		get: return int(_api().runtime.list_child_count(_handle)) if is_live() else 0
	var item_count: int:
		get: return int(_control_get(&"item_count", 0))
		set(value): set_item_count(value)

	func set_item_count(count: int) -> bool:
		if not is_live() or count < 0:
			return false
		_template_version += 1
		if not _apply_templates(0, _select_templates(0, count)):
			return false
		var api := _api()
		var ok: bool = api.runtime.configure_list(_handle, count)
		api.retire_removed()
		return ok

	func notify_inserted(index: int, count := 1) -> bool:
		if not is_live() or index < 0 or index > item_count or count < 0:
			return false
		_template_version += 1
		var sources: Variant = _select_templates(index, item_count + count)
		return sources != null and _api().runtime.list_notify_inserted(_handle, index, count) and _apply_templates(index, sources)

	func notify_removed(index: int, count := 1) -> bool:
		if not is_live() or index < 0 or count < 0 or index > item_count - count:
			return false
		_template_version += 1
		var sources: Variant = _select_templates(index, item_count - count)
		return sources != null and _api().runtime.list_notify_removed(_handle, index, count) and _apply_templates(index, sources)

	func notify_moved(from_index: int, to_index: int) -> bool:
		if not is_live() or mini(from_index, to_index) < 0 or maxi(from_index, to_index) >= item_count:
			return false
		_template_version += 1
		var start := mini(from_index, to_index)
		var sources: Variant = _select_templates(start, item_count)
		return sources != null and _api().runtime.list_notify_moved(_handle, from_index, to_index) and _apply_templates(start, sources)

	func refresh_item(index: int) -> bool:
		return refresh_items(index, 1)

	func refresh_items(start := 0, count := -1) -> bool:
		if count == -1 and start >= 0:
			count = item_count - start
		return is_live() and _api().runtime.list_refresh_items(_handle, start, count)

	func scroll_to_item(index: int, behavior: Variant = ScrollBehavior.SMOOTH) -> bool:
		var animated: bool = behavior if behavior is bool else behavior == ScrollBehavior.SMOOTH
		return is_live() and _api().runtime.list_scroll_to_item(_handle, index, animated)

	func needs_template_choice() -> bool:
		return is_live() and _api().runtime.list_needs_template_choice(_handle)

	func set_template_source(source_handle: int) -> bool:
		return is_live() and _api().runtime.list_set_template(_handle, source_handle)

	func set_item_templates(start: int, sources: PackedInt64Array) -> bool:
		return is_live() and _api().runtime.list_set_templates(_handle, start, sources)

	func raw_set_item_count(count: int) -> bool:
		if not is_live() or count < 0:
			return false
		var api := _api()
		var ok: bool = api.runtime.configure_list(_handle, count)
		api.retire_removed()
		return ok

	func raw_notify_inserted(index: int, count := 1) -> bool:
		return is_live() and _api().runtime.list_notify_inserted(_handle, index, count)

	func raw_notify_removed(index: int, count := 1) -> bool:
		return is_live() and _api().runtime.list_notify_removed(_handle, index, count)

	func raw_notify_moved(from_index: int, to_index: int) -> bool:
		return is_live() and _api().runtime.list_notify_moved(_handle, from_index, to_index)

	func drain_now() -> void:
		if is_live():
			var api := _api()
			api.runtime.list_drain_now(_handle)
			api.drain_binds()

	func drain_pending_binds() -> void:
		if is_live():
			_api().drain_binds()

	func _select_templates(start: int, end: int) -> Variant:
		if not _template_selector.is_valid():
			return PackedInt64Array()
		var api := _api()
		var version := _template_version
		var sources := PackedInt64Array()
		for index in range(start, end):
			var choice := _template_selector.call(index) as UITemplate
			if not is_live() or version != _template_version or choice == null or choice._owner.get_ref() != api or choice._source < 0:
				return null
			if not api.runtime.list_template_is_valid(_handle, choice._source):
				return null
			sources.append(choice._source)
		return sources

	func _apply_templates(start: int, sources: Variant) -> bool:
		if sources == null or not is_live():
			return false
		if not _template_selector.is_valid():
			return true
		return _api().runtime.list_set_templates(_handle, start, sources)

	func _release() -> void:
		_template_selector = Callable()
		_item_template = null
		super._release()

class AnimationHandle extends RefCounted:
	signal released
	signal started
	signal iteration(count: int)
	signal ended
	signal key(progress: float)
	signal hook(name: String)
	var _api_owner: WeakRef
	var _key: int
	var _node_handle: int
	var _name: String

	func _api() -> RefCounted:
		return _api_owner.get_ref() if _api_owner else null

	var name: String:
		get: return _name
	var time: float:
		get: return float(_api().runtime.animation_get(_key, "time")) if _api() and _api().runtime else 0.0
		set(value):
			if _api() and _api().runtime: _api().runtime.animation_set_time(_key, value)
	var is_playing: bool:
		get: return bool(_api().runtime.animation_get(_key, "is_playing")) if _api() and _api().runtime else false

	func pause() -> void:
		if _api() and _api().runtime: _api().runtime.animation_set_state(_key, "paused")

	func resume() -> void:
		if _api() and _api().runtime: _api().runtime.animation_set_state(_key, "playing")

	func stop() -> void:
		var api := _api()
		if api and api.runtime:
			api.runtime.animation_set_state(_key, "stopped")
			api.retire_animation(_key)

	func on_start(callback: Callable) -> AnimationHandle:
		if _api() and callback.is_valid():
			started.connect(callback)
		return self

	func on_end(callback: Callable) -> AnimationHandle:
		if _api() and callback.is_valid():
			ended.connect(callback)
		return self

	func on_key(progress: float, callback: Callable) -> AnimationHandle:
		var api := _api()
		if api and api.runtime and callback.is_valid():
			var registered: Variant = api.runtime.animation_on_key(_key, progress)
			if registered != null:
				key.connect(func(actual: float):
					if actual == registered:
						callback.call())
		return self

	func on_hook(hook_name: String, callback: Callable) -> AnimationHandle:
		if _api() and callback.is_valid():
			hook.connect(func(actual: String):
				if actual == hook_name:
					callback.call())
		return self

	func _release() -> void:
		_api_owner = null
		released.emit()
		for entry: Dictionary in get_signal_list():
			for connection: Dictionary in get_signal_connection_list(entry.name):
				disconnect(entry.name, connection.callable)

class UpdateSubscription extends RefCounted:
	var _api_owner: WeakRef
	var _node_handle: int
	var _callback: Callable
	var _active := true

	func _init(owner: RefCounted, node_handle: int, callback: Callable) -> void:
		_api_owner = weakref(owner)
		_node_handle = node_handle
		_callback = callback

	func dispose() -> void:
		if not _active:
			return
		_active = false
		var owner = _api_owner.get_ref() if _api_owner else null
		if owner:
			owner.unsubscribe_update(self)
		_callback = Callable()
		_api_owner = null

	func _invoke(delta: float) -> void:
		if _active and _callback.is_valid():
			_callback.call(delta)

var runtime: RefCounted
var assets: RefCounted
var stage: Control
var style_sheet: StyleSheet
var events: Events
var _nodes: Dictionary[int, Element] = {}
var _animations: Dictionary[int, AnimationHandle] = {}
var _update_hooks: Dictionary[int, Array] = {}
var _pending_frames: Array[Dictionary] = []
var _dispatching := false
var _dispatch_contact := -2
var _dispatch_press := 0
var _cancelled_presses: Dictionary[int, bool] = {}
var _next_frame: Array[Callable] = []
var _after_layout: Array[Callable] = []
var _timers: Array[Dictionary] = []
var _creating: Dictionary[int, bool] = {}
var _last_tween_ticket := 0

func _init(document: RefCounted, library: RefCounted, control: Control) -> void:
	runtime = document
	assets = library
	stage = control
	style_sheet = StyleSheet.new(self)
	events = Events.new(self)

func wrap_node(handle: int, requested: Script = null) -> Element:
	if runtime == null or handle < 0 or _creating.has(handle):
		return null
	if _nodes.has(handle):
		return _nodes[handle]
	var node: Element
	match runtime.node_type(handle):
		"Button": node = ActionButton.new()
		"Text": node = Text.new()
		"Image": node = YioImage.new()
		"Link": node = Link.new()
		"Slider": node = YioSlider.new()
		"Toggle": node = Toggle.new()
		"RadioButton": node = RadioButton.new()
		"ProgressBar": node = YioProgressBar.new()
		"Dropdown": node = Dropdown.new()
		"OptionItem": node = OptionItem.new()
		"TabList": node = TabList.new()
		"Tab": node = Tab.new()
		"Tree": node = YioTree.new()
		"TreeItem": node = YioTreeItem.new()
		"Container": node = AbsolutePanel.new() if requested == AbsolutePanel else YioContainer.new()
		"Slot": node = Slot.new()
		"CustomElement":
			_creating[handle] = true
			node = stage._create_custom_element(String(runtime.control_get(handle, "tag")))
			_creating.erase(handle)
		"NumberField": node = NumberField.new()
		"TextField": node = TextField.new()
		"TextArea": node = TextArea.new()
		"ListItem": node = ListItem.new()
		"ListView": node = ListView.new()
		"": return null
		_: node = Element.new()
	if runtime == null or node == null or runtime.node_type(handle).is_empty():
		return null
	node._owner = weakref(self)
	node._handle = handle
	_nodes[handle] = node
	return node

func wrap_animation(key: int, node_handle: int) -> AnimationHandle:
	if runtime == null or key < 0:
		return null
	if _animations.has(key):
		return _animations[key]
	var animation := AnimationHandle.new()
	animation._api_owner = weakref(self)
	animation._key = key
	animation._node_handle = node_handle
	animation._name = String(runtime.animation_get(key, "name"))
	_animations[key] = animation
	# Playing the same name or an overlapping channel can remove other players.
	for previous: int in _animations.keys():
		if runtime and _animations.has(previous) and _animations[previous]._node_handle == node_handle and not runtime.animation_is_live(previous):
			retire_animation(previous)
	return animation

func _next_tween_ticket() -> int:
	_last_tween_ticket = (_last_tween_ticket % 0xffffffff) + 1
	return _last_tween_ticket

func subscribe_update(node_handle: int, callback: Callable) -> UpdateSubscription:
	if callback.is_null() or not runtime or runtime.node_type(node_handle).is_empty():
		return null
	var subscription := UpdateSubscription.new(self, node_handle, callback)
	_update_hooks.get_or_add(node_handle, []).append(subscription)
	return subscription

func unsubscribe_update(subscription: UpdateSubscription) -> void:
	var hooks: Array = _update_hooks.get(subscription._node_handle, [])
	hooks.erase(subscription)
	if hooks.is_empty():
		_update_hooks.erase(subscription._node_handle)

func retire_node_updates(node_handle: int) -> void:
	for subscription: UpdateSubscription in _update_hooks.get(node_handle, []):
		subscription._active = false
		subscription._callback = Callable()
		subscription._api_owner = null
	_update_hooks.erase(node_handle)

func update(delta: float) -> void:
	var snapshot: Array[UpdateSubscription] = []
	for hooks: Array in _update_hooks.values():
		snapshot.append_array(hooks)
	for subscription in snapshot:
		if not _can_dispatch():
			return
		if runtime.node_type(subscription._node_handle).is_empty():
			retire_node_updates(subscription._node_handle)
			continue
		subscription._invoke(delta)

func retire_animation(key: int) -> void:
	var animation: AnimationHandle = _animations.get(key)
	if animation:
		_animations.erase(key)
		animation._release()

func retire_animations(node_handle: int) -> void:
	for key: int in _animations.keys():
		var animation: AnimationHandle = _animations[key]
		if animation._node_handle == node_handle:
			retire_animation(key)

func retire_removed() -> void:
	for handle: int in runtime.take_removed():
		var node: Element = _nodes.get(handle)
		if node:
			_nodes.erase(handle)
			node._release()

func close() -> void:
	runtime = null
	assets = null
	stage = null
	events.close()
	_pending_frames.clear()
	_next_frame.clear()
	_after_layout.clear()
	_timers.clear()
	var retired := _nodes.values()
	_nodes.clear()
	for animation: AnimationHandle in _animations.values():
		animation._release()
	_animations.clear()
	for node_handle: int in _update_hooks.keys():
		retire_node_updates(node_handle)
	for node: Element in retired:
		node._release()

func run_before_layout(delta: float) -> void:
	var due := _next_frame
	_next_frame = []
	_run_callbacks(due)
	if not _can_dispatch():
		return
	update(delta)
	if not _can_dispatch():
		return
	var pending := _timers
	_timers = []
	var timers_due: Array[Callable] = []
	for timer in pending:
		timer.remaining -= delta
		if timer.remaining <= 0.0:
			timers_due.append(timer.callback)
		else:
			_timers.append(timer)
	_run_callbacks(timers_due)

func take_after_layout() -> Array[Callable]:
	var due := _after_layout
	_after_layout = []
	return due

func _run_callbacks(due: Array[Callable]) -> void:
	for callback in due:
		if not _can_dispatch():
			return
		if callback.is_valid():
			callback.call()

func bind_row(event: Dictionary) -> void:
	var list := _nodes.get(event.target) as ListView
	if list and list.is_live() and runtime.row_index(event.row) == event.index:
		list.bind_item.emit(wrap_node(event.row), event.index)

func drain_binds() -> void:
	if not _can_dispatch():
		return
	for bind: Dictionary in runtime.take_list_binds():
		if not _can_dispatch():
			return
		bind_row(bind)

func bindings_match(event: Dictionary) -> bool:
	if event.has("row_bindings"):
		var bindings: Dictionary = event.row_bindings
		for row: int in bindings:
			if runtime.row_index(row) != bindings[row]:
				return false
	return true

func cancel_click(contact: int) -> void:
	var press := _dispatch_press if contact == _dispatch_contact else 0
	runtime.cancel_click(contact, press)
	if press != 0:
		_cancelled_presses[press] = true

func _click_cancelled(event: Dictionary) -> bool:
	return event.get("is_click", false) and _cancelled_presses.has(event.get("press", 0))

func _can_dispatch() -> bool:
	return stage != null and not stage.is_queued_for_deletion()

func dispatch_frame(frame: Dictionary, after_layout: Array[Callable]) -> void:
	_pending_frames.append({"binds": frame.binds, "events": frame.events, "after_layout": after_layout})
	if _dispatching:
		return
	# Synchronous layout may produce another batch while a callback is running.
	_dispatching = true
	while not _pending_frames.is_empty() and _can_dispatch():
		_dispatch_batch(_pending_frames.pop_front())
	_pending_frames.clear()
	_cancelled_presses.clear()
	_dispatching = false

func _dispatch_batch(frame: Dictionary) -> void:
	retire_removed()
	_run_callbacks(frame.after_layout)
	for bind: Dictionary in frame.binds:
		if not _can_dispatch():
			return
		bind_row(bind)
	var resume_input := false
	for event: Dictionary in frame.events:
		if not _can_dispatch():
			return
		if event.signal == "discard_dialog_click":
			resume_input = runtime.resolve_dialog_click(event.press, false) or resume_input
			continue
		if event.get("is_click", false) and event.get("press", 0) != 0:
			var hit: int = event.get("click_hit", event.target)
			var deliver: bool = not _click_cancelled(event) and bindings_match(event) and runtime.accepts_pointer_click(hit)
			if event.get("dialog_default", false):
				# Opening or closing the dialog changes the eligibility of this same button.
				resume_input = runtime.resolve_dialog_click(event.press, deliver) or resume_input
			if not deliver:
				continue
		_dispatch_contact = event.get("contact", -2)
		_dispatch_press = event.get("press", 0)
		if event.signal == "pointer_event" and event.gesture == "click":
			stage._text_input.touch_editor(stage, event)
		dispatch(event)
		_dispatch_contact = -2
		_dispatch_press = 0
		if not _can_dispatch():
			return
		if event.signal == "clicked" and not event.button.is_empty() and not _click_cancelled(event):
			if runtime.node_type(event.target) != "" and bindings_match(event):
				stage.emit_signal(&"activated", event.button)
	if resume_input and _can_dispatch():
		stage._advance(0.0)

func dispatch(event: Dictionary) -> void:
	var name := StringName(event.signal)
	if name == &"focus_changed":
		name = &"focus_in" if event.focused else &"focus_out"
	elif name == &"scrolled":
		name = &"scroll_changed"
	if name == &"tween_complete":
		# Send the public tag to routed listeners and keep the ticket for completion matching.
		var target: Element = _nodes.get(event.target)
		var public_event := event.duplicate()
		if event.tag != 0:
			var job: Dictionary = target._tween_jobs.get(event.channel, {}) if target else {}
			if job.get("ticket") != event.tag:
				return
			public_event.tag = job.tag
		events.dispatch(public_event, name)
		events.dispatch(public_event, &"transition_end")
	else:
		events.dispatch(event, name)
	if not _can_dispatch() or _click_cancelled(event):
		return
	if event.has("route"):
		var target := wrap_node(event.target)
		for handle: int in event.route:
			if not target or not target.is_live() or not _can_dispatch() or not bindings_match(event) or _click_cancelled(event):
				return
			var receiver: Element = _nodes.get(handle)
			if receiver and receiver.is_live():
				if event.signal == "pointer_event":
					receiver.pointer_event.emit(event.gesture, target, event.position, event.contact, event.button)
				elif event.signal in ["down", "up", "move", "click", "roll_over", "roll_out", "drag_start", "drag_move", "drag_end", "long_press"]:
					receiver.emit_signal(event.signal, event.position, event.contact, event.button)
				elif event.signal in ["key_down", "key_up"]:
					receiver.emit_signal(event.signal, event.code, event.modifiers)
				elif event.signal == "focus_changed":
					if receiver == target:
						receiver.focus_changed.emit(event.focused)
					if target.is_live() and _can_dispatch() and bindings_match(event):
						receiver.emit_signal(&"focus_in" if event.focused else &"focus_out")
				else:
					receiver.key_event.emit(event.pressed, event.code, event.modifiers)
		return
	var node: Element = _nodes.get(event.target)
	if node == null or not node.is_live() or not bindings_match(event):
		return
	match event.signal:
		"clicked": node.emit_signal(&"clicked")
		"value_changed": node.emit_signal(&"value_changed", event.value)
		"submitted": (node as TextField).submitted.emit(event.value)
		"change_committed": node.emit_signal(&"change_committed", event.value)
		"checked_changed": node.emit_signal(&"checked_changed", event.checked)
		"selection_changed":
			if node is YioTree:
				node.selection_changed.emit(node.selected_item)
			elif node is Dropdown:
				node.selection_changed.emit(event.index, node.selected_value)
			elif node is TabList:
				node.selection_changed.emit(event.index)
		"expanded_changed": (node as YioTreeItem).expanded_changed.emit(event.expanded)
		"tween_complete":
			node._complete_tween(event)
		"transition_snap": node.transition_snap.emit(event.property)
		"animation_start":
			node.animation_start.emit(event.name)
			if _animations.has(event.player): _animations[event.player].started.emit()
		"animation_iteration":
			node.animation_iteration.emit(event.name, int(event.value))
			if _animations.has(event.player): _animations[event.player].iteration.emit(int(event.value))
		"animation_end":
			node.animation_end.emit(event.name)
			if _animations.has(event.player):
				_animations[event.player].ended.emit()
				retire_animation(event.player)
		"animation_key":
			node.animation_key.emit(event.name, event.value)
			if _animations.has(event.player): _animations[event.player].key.emit(event.value)
		"animation_hook":
			node.animation_hook.emit(event.name, event.hook)
			if _animations.has(event.player): _animations[event.player].hook.emit(event.hook)
		"scrolled":
			node.scrolled.emit(event.position, event.delta)
			node.scroll_changed.emit(event.position, event.delta)
		"page_changed": node.page_changed.emit(event.index)
