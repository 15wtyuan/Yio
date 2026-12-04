extends Control

signal activated(element_id: String)
signal load_failed(resource_path: String, reason: String)

@export_file("*.json") var page_path := "res://yio/main.json"
@export_range(-4096, 4096) var stage_order: int:
	get:
		return z_index
	set(value):
		z_index = value
		_refresh_input_owner()
@export var accepts_input := true:
	set(value):
		accepts_input = value
		_refresh_input_owner()

const EXTENSION := "res://addons/yio/yio.gdextension"
const Assets := preload("res://addons/yio/assets.gd")
const RuntimeCanvas := preload("res://addons/yio/runtime_canvas.gd")
const CanvasShader := preload("res://addons/yio/canvas_shader.gd")
const SlotTexture := preload("res://addons/yio/slot_texture.gd")
const World := preload("res://addons/yio/world_bindings.gd")
const Nodes := preload("res://addons/yio/nodes.gd")
const TextInput := preload("res://addons/yio/text_input.gd")
const PointerInput := preload("res://addons/yio/pointer_input.gd")
const StageStack := preload("res://addons/yio/stage_stack.gd")
const EDIT_KEYS := {KEY_UP: 273, KEY_DOWN: 274, KEY_LEFT: 276, KEY_RIGHT: 275,
	KEY_HOME: 278, KEY_END: 279, KEY_BACKSPACE: 8, KEY_DELETE: 127, KEY_ENTER: 13,
	KEY_KP_ENTER: 13, KEY_TAB: 9, KEY_ESCAPE: 27, KEY_SPACE: 32}
var _text_input := TextInput.new()
var _pointer := PointerInput.new()
var _accepted_keys: Dictionary = {}
var _api: Nodes
var assets := Assets.new()
var _canvas: RuntimeCanvas
var _textures: Dictionary[Nodes.Element, SlotTexture] = {}
var _world: Dictionary[Nodes.Element, World.Binding] = {}
var _next_mount := 0
var _document: RefCounted
var _dirty := false
var _component_wrappers: Dictionary[String, GDScript] = {}
var style_sheet: Nodes.StyleSheet:
	get: return _api.style_sheet if _api else null
var focused_node: Nodes.Element:
	get: return _api.wrap_node(_document.focused_handle()) if _api else null
var is_pointer_on_ui: bool:
	get: return _api != null and _document.pointer_on_ui()
var cursor_intent: Nodes.CursorIntent:
	get: return _document.cursor_intent() as Nodes.CursorIntent if _api and _owns_input else Nodes.CursorIntent.ARROW
var root: Nodes.YioContainer:
	get: return _api.wrap_node(_document.root_handle()) as Nodes.YioContainer if _api else null
var layout_size: Vector2:
	get:
		_design_transform()
		return _pointer._root_size
var layout_transform: Transform2D:
	get: return _design_transform()
var safe_viewport_rect: Rect2:
	get:
		if _canvas != null:
			_design_transform()
			return _pointer._safe
		return _pointer._safe_area(self)
var _stack: StageStack
var _owns_input := false
var _exiting_tree := false
var _sync_system_cursor := false
var _cursor_shape := 0
var _hid_mouse := false

func _refresh_input_owner() -> void:
	if _stack:
		_stack.refresh()

func _set_input_owner(active: bool) -> void:
	_owns_input = active
	focus_mode = Control.FOCUS_ALL if active and _canvas else Control.FOCUS_NONE
	if not active:
		_release_input()

func _enter_tree() -> void:
	_exiting_tree = false

func _retiring() -> bool:
	return is_queued_for_deletion() or (_exiting_tree and is_inside_tree())

func _ready() -> void:
	_stack = StageStack.join(self)
	_refresh_input_owner()
	if not resized.is_connected(_invalidate):
		resized.connect(_invalidate)
	if not focus_exited.is_connected(_on_focus_exited):
		focus_exited.connect(_on_focus_exited)
	if not mouse_exited.is_connected(_on_mouse_exited):
		mouse_exited.connect(_on_mouse_exited)
	set_process(false)
	if _document:
		set_process(_canvas != null)
		_invalidate()
		_sync_layout()
	elif not page_path.is_empty():
		load_page(page_path)

func instantiate_page(package: String, template: String) -> Nodes.Element:
	for name_part in [package, template]:
		if name_part in ["", ".", ".."] or name_part.get_file() != name_part or ":" in name_part:
			return null
	var folder := "res://yio" if package == "main" else "res://yio".path_join(package)
	return page_root() if _load_page(folder.path_join(template + ".json"), true) else null

func ensure_runtime() -> bool:
	if _retiring():
		return false
	if _document != null and _canvas != null:
		return true
	if not ClassDB.class_exists(&"YioRuntime"):
		GDExtensionManager.load_extension(EXTENSION)
	if not ClassDB.class_exists(&"YioRuntime"):
		return _fail(EXTENSION, "missing YioRuntime in %s; close the game and run yio upgrade" % EXTENSION)
	var runtime: RefCounted = ClassDB.instantiate(&"YioRuntime")
	var library := Assets.new()
	if FileAccess.file_exists(Assets.ACTIVE):
		var err := library.open()
		if not err.is_empty():
			return _fail(Assets.ACTIVE, err)
	var reason := library.configure_runtime(runtime, get_theme_default_font())
	if reason.is_empty():
		reason = runtime.open_empty()
	if not reason.is_empty():
		return _fail(Assets.ACTIVE, reason)
	if DisplayServer.has_feature(DisplayServer.FEATURE_CLIPBOARD):
		runtime.set_clipboard(DisplayServer)
	_replace_page(runtime, library)
	if _document == runtime and _canvas != null and is_inside_tree():
		_advance(0.0)
	return _document == runtime

func instantiate_component(package: String, template: String) -> Nodes.Element:
	for name_part in [package, template]:
		if name_part in ["", ".", ".."] or name_part.get_file() != name_part or ":" in name_part:
			return null
	if not ensure_runtime():
		return null
	if not _document.package_is_loaded(package):
		var location := assets.root.path_join("ui").path_join(package + ".pkg.bin")
		var file := FileAccess.open(location, FileAccess.READ)
		if file == null:
			return null
		if not _document.register_package(package, file.get_buffer(file.get_length())).is_empty():
			return null
	var handle: int = _document.instantiate_template(package, template)
	if handle < 0:
		return null
	var node := _api.wrap_node(handle)
	if node:
		assets.prepare_subtree(_document, handle)
	return node

func step(delta := 0.0) -> void:
	if _api and _canvas:
		_advance(delta)

func dump_scene_json() -> String:
	return _document.dump_scene_json() if _document and _canvas else "[]"

func set_image_size(path: String, extent: Vector2i) -> void:
	if ensure_runtime():
		_document.set_image_size(path, extent)

func glyph_page_texture(index: int) -> Texture2D:
	return _canvas.glyph_page(index) if _canvas else null

func node_by_handle(handle: int) -> Nodes.Element:
	return _api.wrap_node(handle) if _api and handle >= 0 else null

func register_package_error(name: String, bytes: PackedByteArray) -> String:
	if not ensure_runtime():
		return "stage runtime is not available"
	return _document.register_package(name, bytes)

func cursor_intent_code() -> int:
	return int(_document.cursor_intent()) if _document and _document.has_method("cursor_intent") else 0

func package_has_template(package: String, path: String) -> bool:
	return _document != null and _canvas != null and _document.package_has_template(package, path)

func instantiate_package_template(package: String, path: String) -> Nodes.Element:
	if not ensure_runtime():
		return null
	var handle: int = _document.instantiate_template(package, path)
	if handle < 0:
		return null
	return _api.wrap_node(handle)

func create_node_by_tag(tag: String) -> Nodes.Element:
	if not ensure_runtime():
		return null
	var handle: int = _document.create_node(tag)
	return _api.wrap_node(handle) if handle >= 0 else null

func load_page(path: String) -> bool:
	return _load_page(path, false)

func _load_page(path: String, require_same_document: bool) -> bool:
	# released handlers can reopen a page, but a retiring stage cannot own new bindings.
	if _retiring():
		return false
	var file := FileAccess.open(path, FileAccess.READ)
	if file == null:
		return _fail(path, error_string(FileAccess.get_open_error()))
	var content := file.get_as_text()
	var descriptor = JSON.parse_string(content)
	if descriptor is Dictionary and descriptor.has("previous"):
		var active = assets._read_json(Assets.ACTIVE)
		descriptor = Assets.published_entry(descriptor, active.get("root") if active is Dictionary else null)
	var binary: bool = descriptor is Dictionary and (descriptor.get("format") == 2 or descriptor.get("format") == 3 or descriptor.has("resource_generation") or descriptor.has("binary"))
	if not binary:
		return _fail(path, "binary page descriptor required; run yio build")
	if not ClassDB.class_exists(&"YioRuntime"):
		# A fresh game can launch directly, before the editor has scanned extensions.
		GDExtensionManager.load_extension(EXTENSION)
	if not ClassDB.class_exists(&"YioRuntime"):
		return _fail(path, "missing YioRuntime in %s; close the game and run yio upgrade" % EXTENSION)
	var document: RefCounted = ClassDB.instantiate(&"YioRuntime")
	var metadata := "res://addons/yio/package.json"
	if FileAccess.file_exists(metadata):
		var installed = JSON.parse_string(FileAccess.get_file_as_string(metadata))
		if not installed is Dictionary or not document.has_method("runtime_version") or installed.get("version") != document.runtime_version():
			return _fail(metadata, "Yio runtime version mismatch; close the game and run yio upgrade")
	var library := Assets.new()
	if not _load_binary(document, path, descriptor, library):
		return false
	page_path = path
	_replace_page(document, library)
	if _document == document and _canvas != null and is_inside_tree():
		_advance(0.0)
	# Release callbacks can supersede this install. A typed caller must only bind its own page.
	return not require_same_document or _document == document

func page_root() -> Nodes.Element:
	return _api.wrap_node(_document.page_handle()) if _api else null

func pick(point: Vector2) -> Nodes.Element:
	return _api.wrap_node(_document.pick(point)) if _api else null

func measure_text(text: String, font_family: String, size_pixels: float, max_width := 0.0) -> Nodes.TextMetrics:
	if not _api:
		return null
	var result: Dictionary = _document.measure_text(text, font_family, size_pixels, max_width)
	return Nodes.TextMetrics.new(result) if not result.is_empty() else null

func pump_removed_nodes() -> void:
	if _api:
		_api.retire_removed()

func create(wrapper: Script = Nodes.YioContainer) -> Nodes.Element:
	if not _api:
		return null
	var tag: String
	match wrapper:
		Nodes.YioContainer, Nodes.AbsolutePanel: tag = "div"
		Nodes.Text: tag = "span"
		Nodes.YioImage: tag = "img"
		_: return null
	return _api.wrap_node(_document.create_node(tag), wrapper)

func load_package(name: String, bytes: PackedByteArray) -> Nodes.UIPackage:
	if not _api or not _document.register_package(name, bytes).is_empty():
		return null
	return Nodes.UIPackage.new(_api, name)

func unload_package(name: String) -> bool:
	return _api != null and _document.unregister_package(name)

func register_component(tag: String, wrapper: GDScript) -> bool:
	if not tag.contains("-") or _component_wrappers.has(tag):
		return false
	var base: Script = wrapper
	while base and base != Nodes.CustomElement:
		base = base.get_base_script()
	if base == null:
		return false
	_component_wrappers[tag] = wrapper
	return true

func _create_custom_element(tag: String) -> Nodes.CustomElement:
	var wrapper: GDScript = _component_wrappers.get(tag)
	return wrapper.new() as Nodes.CustomElement if wrapper else Nodes.CustomElement.new()

func call_next_frame(callback: Callable) -> void:
	if _api and callback.is_valid():
		_api._next_frame.append(callback)

func call_after_layout(callback: Callable) -> void:
	if _api and callback.is_valid():
		_api._after_layout.append(callback)

func call_later(seconds: float, callback: Callable) -> void:
	if not _api or not callback.is_valid() or not is_finite(seconds):
		return
	if seconds <= 0.0:
		call_next_frame(callback)
	else:
		_api._timers.append({"remaining": seconds, "callback": callback})

func _owns(slot: Nodes.Element) -> bool:
	return not _retiring() and slot != null and slot.is_live() and slot._api() == _api

func _focus_node(slot: Nodes.Element) -> void:
	_refresh_input_owner()
	if _owns_input and _owns(slot):
		_document.request_node_focus(slot._handle)
		grab_focus()

## The slot owns the unparented scene instance (including its camera) upon success.
func bind_native_scene(slot: Nodes.Element, content: Node3D) -> World.NativeScene:
	if not _owns(slot) or _document.node_type(slot._handle) != "Image":
		return null
	if not is_instance_valid(content) or content.is_queued_for_deletion() or content.get_parent() != null:
		return null
	var binding := World.NativeScene.new()
	if not binding.prepare(slot):
		return null
	if _install_texture(slot, binding) and is_instance_valid(content) and binding.adopt(content):
		return binding
	binding.release()
	return null

func follow_world(slot: Nodes.Element, target: Node3D, camera: Camera3D, viewport_offset := Vector2.ZERO) -> World.Follow:
	if not _owns(slot) or _world.has(slot) or not is_inside_tree():
		return null
	if not World.Binding.alive(target) or not World.Binding.alive(camera) or camera.get_viewport() != get_viewport() or not viewport_offset.is_finite():
		return null
	var binding := World.Follow.new(slot, target)
	binding.camera = camera
	binding.offset = viewport_offset
	_world[slot] = binding
	binding.released.connect(_forget_world.bind(slot), CONNECT_ONE_SHOT)
	return binding

func mount_in_world(slot: Nodes.Element, target: Node3D, pixel_size := 0.01) -> World.Billboard:
	if not _owns(slot) or _world.has(slot) or not is_inside_tree() or not World.Binding.alive(target):
		return null
	if not is_finite(pixel_size) or pixel_size <= 0:
		return null
	_next_mount += 1
	if not _document.set_world_mount(slot._handle, _next_mount):
		return null
	var binding := World.Billboard.new(slot, target)
	_world[slot] = binding
	binding.released.connect(_forget_world.bind(slot), CONNECT_ONE_SHOT)
	binding.attach(self, _canvas, _next_mount, pixel_size)
	return binding if _world.get(slot) == binding else null

func _forget_world(slot: Nodes.Element) -> void:
	_world.erase(slot)

func bind_canvas_shader(slot: Nodes.Element, shader: Shader, texture: Texture2D = null) -> CanvasShader:
	if not _owns(slot) or _document.node_type(slot._handle) != "Image":
		return null
	if shader == null or shader.get_mode() != Shader.MODE_CANVAS_ITEM:
		return null
	if texture != null and (texture.get_width() <= 0 or texture.get_height() <= 0):
		return null
	var binding := CanvasShader.new()
	if not binding.attach(slot, shader, texture):
		return null
	return binding if _install_texture(slot, binding) else null

func _install_texture(slot: Nodes.Element, binding: SlotTexture) -> bool:
	var previous: SlotTexture = _textures.get(slot)
	_textures[slot] = binding
	binding.released.connect(_forget_texture.bind(slot, binding.get_instance_id()), CONNECT_ONE_SHOT)
	if previous:
		previous._release(false)
	if _textures.get(slot) == binding:
		add_child(binding._view)
	return _textures.get(slot) == binding

func _forget_texture(slot: Nodes.Element, id: int) -> void:
	if _textures.has(slot) and _textures[slot].get_instance_id() == id:
		_textures.erase(slot)

func resource_counts() -> Dictionary:
	var counts := _canvas.resource_counts() if _canvas else {
		"items": 0, "groups": 0, "materials": 0, "glyph_pages": 0, "mesh_uploads": 0}
	var shaders := 0
	for binding: SlotTexture in _textures.values():
		shaders += int(binding is CanvasShader)
	counts.merge({"atlas_pages": assets.resident_pages(), "atlas_loads": assets.loads,
		"atlas_evictions": assets.evictions, "shader_bindings": shaders,
		"world_bindings": _world.size() + _textures.size() - shaders})
	return counts

func close_page() -> void:
	_replace_page(null, Assets.new())

func _replace_page(document: RefCounted, library: Assets) -> void:
	_release_input()
	_pointer.reset()
	var active := document != null
	var previous := _api
	var previous_canvas := _canvas
	var previous_textures := _textures
	var previous_world := _world
	_textures = {}
	_world = {}
	_document = document
	assets = library
	_api = Nodes.new(document, library, self) if active else null
	_canvas = RuntimeCanvas.new() if active else null
	set_process(active)
	_invalidate()
	_refresh_input_owner()
	focus_mode = Control.FOCUS_ALL if _canvas and _owns_input else Control.FOCUS_NONE
	# Released callbacks may open another page. Retire only resources from this snapshot.
	if previous:
		previous.close()
	previous_textures.clear()
	previous_world.clear()
	if previous_canvas:
		previous_canvas.clear()

func _exit_tree() -> void:
	_exiting_tree = true
	var stack := _stack
	_stack = null
	if stack:
		stack.remove(self)
	close_page()
	request_ready()

func _load_binary(runtime: RefCounted, path: String, descriptor: Dictionary, library: Assets) -> bool:
	var bundled: bool = descriptor.get("format") == 3
	var resource_error := ""
	if not bundled and descriptor.has("resource_generation"):
		var generation = descriptor.resource_generation
		if not generation is String or generation != generation.get_file():
			return _fail(path, "invalid generation in " + path)
		resource_error = library.open_generation("generations/" + generation, path)
	elif bundled or FileAccess.file_exists(Assets.ACTIVE):
		resource_error = library.open()
	if not resource_error.is_empty():
		return _fail(path, resource_error)
	var package = descriptor.get("package", "main")
	var template = descriptor.get("template")
	if not package is String or not template is String or template.is_empty():
		return _fail(path, "invalid package or template in page descriptor")
	var location: String
	var viewport_root := false
	var page_defaults: bool = descriptor.get("layout") == "viewport"
	if bundled:
		if not template in library.manifest.get("pages", {}).get(package, []):
			return _fail(path, "template missing from active generation")
		location = library.root.path_join("ui").path_join(package + ".pkg.bin")
		page_defaults = library.manifest.get("page_layout") == "viewport"
		viewport_root = not page_defaults and library.fits_viewport(package, template)
	elif descriptor.has("resource_generation"):
		location = library.root.path_join("page.pkg.bin")
	else:
		if not descriptor.get("binary") is String or descriptor.binary.is_empty() or descriptor.binary != descriptor.binary.get_file():
			return _fail(path, "expected a sibling .pkg.bin in page descriptor")
		location = path.get_base_dir().path_join(descriptor.binary)
	var file := FileAccess.open(location, FileAccess.READ)
	if file == null:
		return _fail(location, error_string(FileAccess.get_open_error()))
	var reason := library.configure_runtime(runtime, get_theme_default_font())
	if reason.is_empty():
		reason = runtime.open_package(package, template, file.get_buffer(file.get_length()), viewport_root, page_defaults)
	if not reason.is_empty():
		return _fail(location, reason)
	if DisplayServer.has_feature(DisplayServer.FEATURE_CLIPBOARD):
		runtime.set_clipboard(DisplayServer)
	library.prepare_subtree(runtime, runtime.page_handle())
	return true

func _process(delta: float) -> void:
	var api := _api
	if not api:
		return
	api.run_before_layout(delta)
	if api != _api or is_queued_for_deletion():
		return
	_advance(delta, api.take_after_layout())

func _advance(delta: float, after_layout: Array[Callable] = []) -> void:
	var document := _document
	_dirty = false
	var layout := _pointer.layout(self, document, assets.manifest)
	for binding: SlotTexture in _textures.values():
		if binding is World.NativeScene:
			binding.check_content()
			if document != _document or is_queued_for_deletion():
				return
	for binding: World.Binding in _world.values():
		binding.update(self)
		if document != _document or is_queued_for_deletion():
			return
	var frame: Dictionary = document.advance(layout, delta)
	for binding: World.Binding in _world.values():
		if binding is World.Billboard:
			binding.fit_slot()
			if document != _document or is_queued_for_deletion():
				return
	for binding: SlotTexture in _textures.values():
		binding.fit_slot()
		if document != _document or is_queued_for_deletion():
			return
	_text_input.sync(self, document, _pointer.layout_transform)
	_sync_cursor(document)
	_pointer.transform = _pointer.layout_transform.translated(_text_input.keyboard_offset(self, _pointer.layout_transform))
	assets.advance_idle(delta)
	_canvas.apply(self, assets, frame, _pointer.transform)
	_api.dispatch_frame(frame, after_layout)

func _fail(path: String, reason: String) -> bool:
	push_error("Yio: %s: %s" % [path, reason])
	load_failed.emit(path, reason)
	return false

func set_text(element_id: String, value: String) -> bool:
	if _document == null or not _document.set_text(element_id, value):
		return false
	if _canvas != null:
		assets.prepare_text(_document, value)
	_invalidate()
	return true

func set_class(element_id: String, class_name_to_set: String, enabled: bool) -> bool:
	if _document == null or not _document.set_class(element_id, class_name_to_set, enabled):
		return false
	_invalidate()
	return true

func element(element_id: String) -> Dictionary:
	_sync_layout()
	return _document.element(element_id) if _canvas != null else {}

func _invalidate() -> void:
	_dirty = true

func _sync_layout() -> void:
	if _dirty and _document != null and _canvas != null:
		_advance(0.0)

func set_preedit(text: String, caret := 0) -> void:
	if _canvas and has_focus():
		assets.prepare_text(_document, text)
		_text_input.set_preedit(self, _document, text, caret)

func _sync_cursor(document: RefCounted) -> void:
	if not _sync_system_cursor:
		return
	var intent := int(document.cursor_intent()) if _owns_input and document else 0
	if intent == _cursor_shape:
		return
	_cursor_shape = intent
	if intent == 2 and Input.mouse_mode == Input.MOUSE_MODE_VISIBLE:
		_hid_mouse = true
		Input.mouse_mode = Input.MOUSE_MODE_HIDDEN
	elif intent != 2:
		if _hid_mouse and Input.mouse_mode == Input.MOUSE_MODE_HIDDEN:
			Input.mouse_mode = Input.MOUSE_MODE_VISIBLE
		_hid_mouse = false
		mouse_default_cursor_shape = Control.CURSOR_POINTING_HAND if intent == 1 else Control.CURSOR_ARROW
		Input.set_default_cursor_shape(Input.CURSOR_POINTING_HAND if intent == 1 else Input.CURSOR_ARROW)

func _release_input() -> void:
	_text_input.release(self)
	if _hid_mouse and Input.mouse_mode == Input.MOUSE_MODE_HIDDEN:
		Input.mouse_mode = Input.MOUSE_MODE_VISIBLE
	_hid_mouse = false
	if _cursor_shape == 1:
		mouse_default_cursor_shape = Control.CURSOR_ARROW
		Input.set_default_cursor_shape(Input.CURSOR_ARROW)
	_cursor_shape = 0
	for key in _accepted_keys:
		_accepted_keys[key] = false
	if _document and _document.has_method("focused_handle"):
		_pointer.cancel(_document)

func _on_focus_exited() -> void:
	_release_input()
	if _canvas:
		_document.request_node_focus(-1)

func _on_mouse_exited() -> void:
	if _canvas:
		_pointer.leave_mouse(_document)

func _notification(what: int) -> void:
	if what in [NOTIFICATION_VISIBILITY_CHANGED, NOTIFICATION_MOVED_IN_PARENT, NOTIFICATION_PAUSED, NOTIFICATION_UNPAUSED]:
		_refresh_input_owner()
	elif what == NOTIFICATION_OS_IME_UPDATE and has_focus():
		set_preedit(DisplayServer.ime_get_text(), DisplayServer.ime_get_selection().x)
	elif what == NOTIFICATION_WM_MOUSE_EXIT:
		_on_mouse_exited()
	elif what in [NOTIFICATION_WM_WINDOW_FOCUS_OUT, NOTIFICATION_APPLICATION_FOCUS_OUT, NOTIFICATION_APPLICATION_PAUSED]:
		_release_input()
		_accepted_keys.clear()
		_text_input.window_focus(self, false)
	elif what in [NOTIFICATION_WM_WINDOW_FOCUS_IN, NOTIFICATION_APPLICATION_FOCUS_IN, NOTIFICATION_APPLICATION_RESUMED]:
		_text_input.window_focus(self, true)

func _design_transform() -> Transform2D:
	if _dirty and _canvas != null:
		# A game can query the new size before the next frame dispatches its queued input.
		_pointer.layout(self, _document, assets.manifest)
	return _pointer.transform

func design_to_local(point: Vector2) -> Vector2:
	return _design_transform() * point

func local_to_design(point: Vector2) -> Vector2:
	return _design_transform().affine_inverse() * point

func design_to_viewport(point: Vector2) -> Vector2:
	return get_global_transform_with_canvas() * design_to_local(point)

func viewport_to_design(point: Vector2) -> Vector2:
	return local_to_design(get_global_transform_with_canvas().affine_inverse() * point)

func set_safe_insets(insets: Vector4) -> bool:
	if not _pointer.set_safe_insets(insets):
		return false
	_invalidate()
	_sync_layout()
	return true

func set_adapt_mode(mode: String) -> bool:
	if not _pointer.set_adapt_mode(mode):
		return false
	_invalidate()
	_sync_layout()
	return true

func use_display_safe_area() -> void:
	_pointer.use_display_safe_area()
	_invalidate()
	_sync_layout()

func _key_code(key: Key) -> int:
	if key >= KEY_A and key <= KEY_Z:
		return key - KEY_A + 97
	if key >= KEY_0 and key <= KEY_9:
		return key - KEY_0 + 48
	if key >= KEY_F1 and key <= KEY_F12:
		return key - KEY_F1 + 282
	return EDIT_KEYS.get(key, 0)

func _input(event: InputEvent) -> void:
	# Parent z, canvas layers and queued deletion can change without a stage notification.
	if _stack and (_owns_input or not _stack.owner or not _stack.owner.can_process() or not _stack.owner.is_processing_input()):
		_stack.refresh()
	# Finish an accepted key pair even if its key-down opened a higher stage.
	if event is InputEventKey and not event.pressed and not has_focus() and _accepted_keys.erase(event.keycode):
		get_viewport().set_input_as_handled()

func _route_key(event: InputEventKey) -> void:
	var document := _document
	# A queued click and a key can arrive before the next process frame.
	_advance(0.0)
	if document != _document or not _owns_input or is_queued_for_deletion():
		return
	var code := _key_code(event.keycode)
	if event.pressed:
		var consumed_by_ime := _text_input.consume_key(self, event)
		var focused: int = document.focused_handle()
		var text_control: bool = focused >= 0 and document.node_type(focused) in ["TextField", "TextArea", "NumberField"]
		var navigation := event.keycode in [KEY_ENTER, KEY_KP_ENTER, KEY_ESCAPE, KEY_SPACE, KEY_UP, KEY_DOWN, KEY_LEFT, KEY_RIGHT, KEY_HOME, KEY_END]
		if consumed_by_ime or document.has_modal() or text_control or event.keycode == KEY_TAB or (focused >= 0 and navigation):
			accept_event()
			_accepted_keys[event.keycode] = not consumed_by_ime
		if consumed_by_ime:
			return
	elif _accepted_keys.has(event.keycode):
		# Escape may have blurred the field or closed a modal on the preceding key-down.
		accept_event()
		var deliver: bool = _accepted_keys[event.keycode]
		_accepted_keys.erase(event.keycode)
		if not deliver:
			return
	var mods := int(event.shift_pressed) | (int(event.ctrl_pressed or event.meta_pressed) << 1) | (int(event.alt_pressed) << 2)
	var paste := event.pressed and event.keycode == KEY_V and event.is_command_or_control_pressed()
	if paste and document.focused_editor() >= 0 and DisplayServer.has_feature(DisplayServer.FEATURE_CLIPBOARD):
		assets.prepare_text(document, DisplayServer.clipboard_get())
	if event.pressed and event.unicode >= 32:
		assets.prepare_text(document, String.chr(event.unicode))
	document.key_input(code, mods, event.pressed, event.unicode)
	_advance(0.0)

func _has_point(point: Vector2) -> bool:
	if not _owns_input or _canvas == null or not Rect2(Vector2.ZERO, size).has_point(point):
		return false
	_sync_layout()
	return _owns_input and _canvas != null and _document.is_ui_at(local_to_design(point))

func _gui_input(event: InputEvent) -> void:
	if not _owns_input or _canvas == null:
		return
	_sync_layout()
	if _canvas == null or not _owns_input:
		return
	if event is InputEventKey:
		_route_key(event)
	elif _pointer.suppresses_mouse(event):
		accept_event()
	elif _pointer.handle(_document, event):
		if event is InputEventScreenTouch or (event is InputEventMouseButton and event.button_index == MOUSE_BUTTON_LEFT):
			if event.pressed:
				grab_focus()
			else:
				_text_input.pointer_released()
		accept_event()
