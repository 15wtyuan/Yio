extends RefCounted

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
			var api := _api()
			api.runtime.request_node_focus(_handle)
			api.stage.grab_focus()

	func set_pointer_capture(contact: int) -> void:
		if is_live(): _api().runtime.set_pointer_capture(_handle, contact)

	func cancel_click(contact: int) -> void:
		if is_live(): _api().runtime.cancel_click(contact)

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

	func _api() -> RefCounted:
		return _owner.get_ref() if _owner else null

	func is_live() -> bool:
		var api := _api()
		return api != null and api.runtime != null and api.runtime.node_type(_handle) != ""

	func find(id: String) -> Element:
		var api := _api()
		return api.wrap_node(api.runtime.find_descendant(_handle, id)) if is_live() else null

	func query(selector: String) -> Array[Element]:
		var result: Array[Element] = []
		if is_live():
			for handle: int in _api().runtime.query_descendants(_handle, selector):
				result.append(_api().wrap_node(handle))
		return result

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

	func on_update(callback: Callable) -> UpdateSubscription:
		return _api().subscribe_update(_handle, callback) if is_live() else null

	var rect: Rect2:
		get:
			return _api().runtime.node_rect(_handle) if is_live() else Rect2()

	var id: String:
		get:
			return _api().runtime.node_id(_handle) if is_live() else ""

	var parent: Element:
		get:
			if not is_live(): return null
			var handle: int = _api().runtime.parent_handle(_handle)
			return _api().wrap_node(handle) if handle >= 0 else null

	var is_disposed: bool:
		get: return not is_live()

	var classes: ClassList:
		get: return ClassList.new(self)

	var scroll_position: Vector2:
		get:
			return _api().runtime.scroll_position(_handle) if is_live() else Vector2.ZERO

	var page_index: int:
		get:
			return _api().runtime.page_index(_handle) if is_live() else -1

	func scroll_to_page(index: int, animated := false) -> void:
		if is_live():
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

	func _release() -> void:
		var api := _api()
		if api:
			api.retire_animations(_handle)
			api.retire_node_updates(_handle)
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
		set(value):
			if is_live() and _api().runtime.write_text(_handle, value):
				_api().assets.prepare_text(_api().runtime, value)

class ActionButton extends Element:
	signal clicked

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

	func get_child_index(child: Element) -> int:
		return _api().runtime.child_index(_handle, child._handle) if is_live() and child and child.is_live() else -1

	func add_child(child: Element) -> bool:
		return insert_child(child, -1)

	func insert_child(child: Element, index: int) -> bool:
		return is_live() and child and child.is_live() and _api().runtime.attach_child(_handle, child._handle, index)

	func remove_child(child: Element) -> bool:
		return is_live() and child and child.is_live() and get_child_index(child) >= 0 and _api().runtime.remove_from_parent(child._handle)

	func set_child_index(child: Element, index: int) -> bool:
		return is_live() and child and child.is_live() and _api().runtime.set_child_index(_handle, child._handle, index)

	func swap_children(first: Element, second: Element) -> bool:
		return is_live() and first and second and _api().runtime.swap_children(_handle, first._handle, second._handle)

	func swap_children_at(first: int, second: int) -> bool:
		var a := child_at(first)
		var b := child_at(second)
		return swap_children(a, b)

class AbsolutePanel extends YioContainer:
	pass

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
	func set_src(value: String) -> bool:
		return set_image(value)

class Link extends Element:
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
	var value: float:
		get: return float(_control_get(&"value", 0.0))
		set(v): _control_set(&"value", v)
	var min_value: float:
		get: return float(_control_get(&"min", 0.0))
		set(v): _control_set(&"min", v)
	var max_value: float:
		get: return float(_control_get(&"max", 100.0))
		set(v): _control_set(&"max", v)
	var is_indeterminate: bool:
		get: return bool(_control_get(&"indeterminate", false))
		set(v): _control_set(&"indeterminate", v)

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

class OptionItem extends Element:
	var value: String:
		get: return String(_control_get(&"option_value", ""))
	var index: int:
		get: return int(_control_get(&"option_index", -1))
	var selected: bool:
		get: return bool(_control_get(&"selected", false))

class TabList extends Element:
	signal selection_changed(index: int)
	var selected_index: int:
		get: return int(_control_get(&"selected_index", 0))
		set(v): _control_set(&"selected_index", v)
	var manual_activation: bool:
		get: return bool(_control_get(&"manual_activation", false))
		set(v): _control_set(&"manual_activation", v)

class Tab extends Element:
	var selected: bool:
		get: return bool(_control_get(&"selected", false))


class YioTree extends Element:
	signal selection_changed(item: YioTreeItem)
	var selected_item: YioTreeItem:
		get:
			var handle := int(_control_get(&"selected", -1))
			return _api().wrap_node(handle) as YioTreeItem if handle >= 0 else null
		set(item):
			_control_set(&"selected", item._handle if item else -1)

	func expand_all() -> void:
		if is_live(): _api().runtime.set_tree_expanded(_handle, true)

	func collapse_all() -> void:
		if is_live(): _api().runtime.set_tree_expanded(_handle, false)

class YioTreeItem extends Element:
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

	func select() -> void:
		if is_live(): _api().runtime.select_tree_item(_handle)

class NumberField extends Element:
	signal value_changed(value: float)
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
	var item_count: int:
		get: return int(_control_get(&"item_count", 0))
		set(value): set_item_count(value)

	func set_item_count(count: int) -> bool:
		if not is_live():
			return false
		var api := _api()
		var ok: bool = api.runtime.configure_list(_handle, count)
		api.retire_removed()
		return ok

	func notify_inserted(index: int, count := 1) -> bool:
		return is_live() and _api().runtime.list_notify_inserted(_handle, index, count)

	func notify_removed(index: int, count := 1) -> bool:
		return is_live() and _api().runtime.list_notify_removed(_handle, index, count)

	func notify_moved(from_index: int, to_index: int) -> bool:
		return is_live() and _api().runtime.list_notify_moved(_handle, from_index, to_index)

	func refresh_item(index: int) -> bool:
		return refresh_items(index, 1)

	func refresh_items(start: int, count: int) -> bool:
		return is_live() and _api().runtime.list_refresh_items(_handle, start, count)

	func scroll_to_item(index: int, animated := true) -> bool:
		return is_live() and _api().runtime.list_scroll_to_item(_handle, index, animated)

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

	func _api() -> RefCounted:
		return _api_owner.get_ref() if _api_owner else null

	var name: String:
		get: return String(_api().runtime.animation_get(_key, "name")) if _api() and _api().runtime else ""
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
		started.connect(callback)
		return self

	func on_end(callback: Callable) -> AnimationHandle:
		ended.connect(callback)
		return self

	func on_key(progress: float, callback: Callable) -> AnimationHandle:
		var api := _api()
		if api and api.runtime and api.runtime.animation_on_key(_key, progress):
			key.connect(func(_actual: float): callback.call())
		return self

	func on_hook(hook_name: String, callback: Callable) -> AnimationHandle:
		hook.connect(func(actual: String):
			if actual == hook_name: callback.call())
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
var _nodes: Dictionary[int, Element] = {}
var _animations: Dictionary[int, AnimationHandle] = {}
var _update_hooks: Dictionary[int, Array] = {}

func _init(document: RefCounted, library: RefCounted, control: Control) -> void:
	runtime = document
	assets = library
	stage = control

func wrap_node(handle: int) -> Element:
	if runtime == null or handle < 0:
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
		"Container": node = YioContainer.new()
		"Slot": node = Slot.new()
		"CustomElement": node = CustomElement.new()
		"NumberField": node = NumberField.new()
		"TextField": node = TextField.new()
		"TextArea": node = TextArea.new()
		"ListItem": node = ListItem.new()
		"ListView": node = ListView.new()
		"": return null
		_: node = Element.new()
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
	_animations[key] = animation
	return animation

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
	for node_handle: int in _update_hooks.keys():
		if runtime == null or runtime.node_type(node_handle).is_empty():
			retire_node_updates(node_handle)
			continue
		for subscription: UpdateSubscription in _update_hooks.get(node_handle, []).duplicate():
			subscription._invoke(delta)
			if runtime == null:
				return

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
	var retired := _nodes.values()
	_nodes.clear()
	for animation: AnimationHandle in _animations.values():
		animation._release()
	_animations.clear()
	for node_handle: int in _update_hooks.keys():
		retire_node_updates(node_handle)
	for node: Element in retired:
		node._release()

func bind_row(event: Dictionary) -> void:
	var list := _nodes.get(event.target) as ListView
	if list and list.is_live() and runtime.row_index(event.row) == event.index:
		list.bind_item.emit(wrap_node(event.row), event.index)

func bindings_match(event: Dictionary) -> bool:
	if event.has("row_bindings"):
		var bindings: Dictionary = event.row_bindings
		for row: int in bindings:
			if runtime.row_index(row) != bindings[row]:
				return false
	return true

func dispatch(event: Dictionary) -> void:
	if event.has("route"):
		var target := wrap_node(event.target)
		for handle: int in event.route:
			if not target or not target.is_live() or stage.is_queued_for_deletion() or not bindings_match(event):
				return
			var receiver: Element = _nodes.get(handle)
			if receiver and receiver.is_live():
				if event.signal == "pointer_event":
					receiver.pointer_event.emit(event.gesture, target, event.position, event.contact, event.button)
				elif event.signal in ["down", "up", "move", "click", "roll_over", "roll_out", "drag_start", "drag_move", "drag_end", "long_press"]:
					receiver.emit_signal(event.signal, event.position, event.contact, event.button)
				elif event.signal in ["key_down", "key_up"]:
					receiver.emit_signal(event.signal, event.code, event.modifiers)
				else:
					receiver.key_event.emit(event.pressed, event.code, event.modifiers)
		return
	var node: Element = _nodes.get(event.target)
	if node == null or not node.is_live() or not bindings_match(event):
		return
	match event.signal:
		"focus_changed":
			node.focus_changed.emit(event.focused)
			if event.focused:
				node.focus_in.emit()
			else:
				node.focus_out.emit()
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
			node.tween_complete.emit(event.property, event.tag)
			node.transition_end.emit(event.property)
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
