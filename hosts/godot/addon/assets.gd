extends RefCounted

const ACTIVE := "res://yio_resources/active.json"

var root := ""
var manifest: Dictionary = {}
var loads := 0
var evictions := 0
var atlas_idle_seconds := 0.0
var _idle: Dictionary[String, float] = {}
var _sprites: Dictionary = {}
var _pages: Dictionary = {}
var texture_views: Dictionary[String, SubViewport] = {}
var _fonts: Dictionary = {}
var _system_faces: Array[FontFile] = []
var _checked_chars: Dictionary = {}
var _fallbacks := PackedStringArray()
var _generation_lease: RefCounted

static func published_entry(entry: Dictionary, active_root: Variant) -> Dictionary:
	while entry.get("format") == 3 and entry.get("previous") is Dictionary and entry.get("previous_active") == active_root:
		entry = entry.previous
	return entry

func open() -> String:
	var active = _read_json(ACTIVE)
	if not active is Dictionary or active.get("version") != 1:
		return "missing or invalid " + ACTIVE
	return open_generation(active.get("root"), ACTIVE)

func open_generation(generation: Variant, source: String = ACTIVE) -> String:
	if not generation is String or generation.get_base_dir() != "generations" or not generation.begins_with("generations/build-") or generation.contains(".."):
		return "invalid generation in " + source
	var next: String = ACTIVE.get_base_dir().path_join(generation)
	if root == next:
		return ""
	var lease: RefCounted
	var marker := next.path_join(".yio-page.lock")
	if FileAccess.file_exists(marker):
		lease = ClassDB.instantiate(&"YioPageLease")
		if lease == null or not lease.acquire(ProjectSettings.globalize_path(marker)):
			return "cannot retain resource generation " + next + " referenced by " + source
	var catalog = _read_json(next.path_join("yio.runtime.json"))
	if not catalog is Dictionary or catalog.get("version") != 1:
		return "invalid runtime manifest in " + next
	var sprites: Dictionary = {}
	for atlas in catalog.get("atlases", []):
		var path := next.path_join("atlas/%s.atlas.json" % atlas)
		var map = _read_json(path)
		if not map is Dictionary or not map.has("sprites") or not map.has("pages"):
			return "invalid atlas " + path
		for key in map.sprites:
			var sprite: Dictionary = map.sprites[key].duplicate()
			sprite.file = map.pages[int(sprite.page)]
			sprites[key] = sprite
	root = next
	_generation_lease = lease
	manifest = catalog
	_sprites = sprites
	_pages.clear()
	_idle.clear()
	_fonts.clear()
	return ""

func sprite(key: String) -> AtlasTexture:
	if not _sprites.has(key):
		return null
	var item: Dictionary = _sprites[key]
	var page: ImageTexture = _pages.get(item.file)
	if page == null:
		var bytes := FileAccess.get_file_as_bytes(root.path_join("atlas").path_join(item.file))
		var source := Image.new()
		if bytes.is_empty() or source.load_png_from_buffer(bytes) != OK:
			return null
		page = ImageTexture.create_from_image(source)
		_pages[item.file] = page
		loads += 1
	var result := AtlasTexture.new()
	result.atlas = page
	var size := page.get_size()
	result.region = Rect2(roundf(item.uv[0]*size.x),roundf(item.uv[1]*size.y),item.orig[0],item.orig[1])
	return result

# AtlasTexture keeps its page alive after eviction as long as a caller holds the sprite.
func retain_sprites(keys: PackedStringArray) -> void:
	var keep: Dictionary = {}
	for key in keys:
		if _sprites.has(key):
			keep[_sprites[key].file] = true
		elif texture_views.has(key):
			keep[key] = true
	for key: String in texture_views:
		# WHEN_VISIBLE starts updating a frame after the slot first appears.
		if keep.has(key):
			texture_views[key].render_target_update_mode = SubViewport.UPDATE_ALWAYS
		else:
			suspend_view(texture_views[key])
	for file in _pages.keys():
		if keep.has(file):
			_idle.erase(file)
		elif atlas_idle_seconds <= 0.0:
			_idle.erase(file)
			_pages.erase(file)
			evictions += 1
		elif not _idle.has(file):
			_idle[file] = 0.0

func advance_idle(delta: float) -> void:
	if _idle.is_empty() or delta <= 0.0:
		return
	for file: String in _idle.keys():
		_idle[file] += delta
		if _idle[file] >= atlas_idle_seconds:
			_idle.erase(file)
			_pages.erase(file)
			evictions += 1

static func suspend_view(view: SubViewport) -> void:
	view.render_target_update_mode = SubViewport.UPDATE_DISABLED
	RenderingServer.viewport_set_parent_viewport(view.get_viewport_rid(), RID())

func resident_pages() -> int:
	return _pages.size()

func external_texture(key: String) -> Texture2D:
	return texture_views[key].get_texture() if texture_views.has(key) else null

func fits_viewport(package: String, template: String) -> bool:
	if manifest.has("viewport_pages"):
		return template in manifest.viewport_pages.get(package, [])
	# Older generations recorded the page layout convention only in the optional JSON copy.
	var folder := "" if package == "main" else package
	var previous = _read_json(root.path_join("pages").path_join(folder).path_join(template + ".json"))
	return previous is Dictionary and previous.has("elements")

func configure_runtime(runtime: RefCounted, theme_font: Font) -> String:
	_system_faces.clear()
	_checked_chars.clear()
	_fallbacks.clear()
	var has_default := false
	for entry in manifest.get("fonts", []):
		var path := root.path_join("fonts").path_join(entry.file)
		var error: String = runtime.register_font(entry.family, FileAccess.get_file_as_bytes(path), entry.default)
		if not error.is_empty():
			return "%s: %s" % [path, error]
		has_default = has_default or entry.default
		if entry.fallback:
			_fallbacks.append(entry.family)
	if not has_default:
		var face := theme_font as FontFile
		if face == null:
			face = ThemeDB.fallback_font as FontFile
		if face == null or not runtime.register_font("Godot theme", face.data, true).is_empty():
			# Godot's built-in theme uses WOFF2. The shared runtime reads SFNT fonts.
			var path := OS.get_system_font_path("sans-serif")
			if path.is_empty():
				return "no system font available; configure a default font with yio font set"
			face = FontFile.new()
			face.data = FileAccess.get_file_as_bytes(path)
			var reason: String = runtime.register_font("Godot theme", face.data, true)
			if not reason.is_empty():
				return "%s: %s" % [path, reason]
		_system_faces.append(face)
	runtime.set_fallbacks(_fallbacks)
	for key: String in _sprites:
		var original: Array = _sprites[key].orig
		runtime.set_image_size(key, Vector2i(original[0], original[1]))
	return ""

func prepare_subtree(runtime: RefCounted, handle: int) -> void:
	if not _system_faces.is_empty():
		prepare_text(runtime, runtime.read_text(handle))

func prepare_text(runtime: RefCounted, text: String) -> void:
	if _system_faces.is_empty():
		return
	for ch in text:
		var code := ch.unicode_at(0)
		if _checked_chars.has(code):
			continue
		_checked_chars[code] = true
		if _system_faces.any(func(face: FontFile) -> bool: return face.has_char(code)):
			continue
		for path in OS.get_system_font_path_for_text("sans-serif", ch, TranslationServer.get_locale()):
			if path in _fallbacks:
				continue
			var face := FontFile.new()
			face.data = FileAccess.get_file_as_bytes(path)
			if face.has_char(code) and runtime.register_font(path, face.data, false).is_empty():
				_system_faces.append(face)
				_fallbacks.append(path)
				runtime.set_fallbacks(_fallbacks)
				break

func font(family := "") -> Font:
	for entry in manifest.get("fonts", []):
		if entry.family == family or (family.is_empty() and entry.default):
			var face := _face(entry)
			if face != null:
				var fallbacks: Array[Font] = []
				for other in manifest.fonts:
					if other.fallback and other.family != entry.family:
						var fallback := _face(other)
						if fallback != null:
							fallbacks.append(fallback)
				face.fallbacks = fallbacks
			return face
	return null

func _face(entry: Dictionary) -> FontFile:
	if not _fonts.has(entry.family):
		var bytes := FileAccess.get_file_as_bytes(root.path_join("fonts").path_join(entry.file))
		if bytes.is_empty():
			return null
		var face := FontFile.new()
		face.data = bytes
		_fonts[entry.family] = face
	return _fonts[entry.family]

func _read_json(path: String) -> Variant:
	if not FileAccess.file_exists(path):
		return null
	return JSON.parse_string(FileAccess.get_file_as_string(path))
