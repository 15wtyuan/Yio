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

	var focused: bool:
		get:
			return is_live() and _api().runtime.focused_handle() == _handle

	func focus() -> void:
		if is_live():
			_api().stage._focus_node(self)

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

	## The SDK distinguishes TextNode from TextElement even though both expose UI.Text here.
	func node_kind_code() -> int:
		return _api().runtime.node_kind_code(_handle) if is_live() else -1

	var rect: Rect2:
		get:
			return _api().runtime.node_rect(_handle) if is_live() else Rect2()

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

	func _release() -> void:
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

class NumberField extends Element:
	signal value_changed(value: float)
	var value: float:
		get:
			return _api().runtime.number_value(_handle) if is_live() else NAN
		set(number):
			if is_live():
				_api().runtime.write_number(_handle, number)

class TextField extends Element:
	signal value_changed(value: String)
	signal submitted(value: String)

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

class ListItem extends Element:
	signal clicked
	var index: int:
		get:
			return _api().runtime.row_index(_handle) if is_live() else -1

class ListView extends Element:
	signal bind_item(row: ListItem, index: int)

	func set_item_count(count: int) -> bool:
		if not is_live():
			return false
		var api := _api()
		var ok: bool = api.runtime.configure_list(_handle, count)
		api.retire_removed()
		return ok

var runtime: RefCounted
var assets: RefCounted
var stage: Control
var _nodes: Dictionary[int, Element] = {}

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
				else:
					receiver.key_event.emit(event.pressed, event.code, event.modifiers)
		return
	var node: Element = _nodes.get(event.target)
	if node == null or not node.is_live() or not bindings_match(event):
		return
	match event.signal:
		"focus_changed": node.focus_changed.emit(event.focused)
		"clicked": node.emit_signal(&"clicked")
		"value_changed": node.emit_signal(&"value_changed", event.value)
		"submitted": (node as TextField).submitted.emit(event.value)
		"scrolled": node.scrolled.emit(event.position, event.delta)
		"page_changed": node.page_changed.emit(event.index)
