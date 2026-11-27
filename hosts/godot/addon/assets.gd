extends RefCounted

const ACTIVE := "res://yio_resources/active.json"

var root := ""
var manifest: Dictionary = {}
var loads := 0
var evictions := 0
var _sprites: Dictionary = {}
var _pages: Dictionary = {}
var _fonts: Dictionary = {}

func open() -> String:
	var active = _read_json(ACTIVE)
	if not active is Dictionary or active.get("version") != 1:
		return "missing or invalid " + ACTIVE
	var generation: String = active.get("root", "")
	if not generation.begins_with("generations/build-") or generation.contains(".."):
		return "invalid generation in " + ACTIVE
	var next := ACTIVE.get_base_dir().path_join(generation)
	if root == next:
		return ""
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
	manifest = catalog
	_sprites = sprites
	_pages.clear()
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

# Pass the sprite keys retained by visible pages after replacing a page. AtlasTexture keeps
# an outstanding caller's texture alive until the last draw using it finishes.
func retain_sprites(keys: PackedStringArray) -> void:
	var keep: Dictionary = {}
	for key in keys:
		if _sprites.has(key):
			keep[_sprites[key].file] = true
	for file in _pages.keys():
		if not keep.has(file):
			_pages.erase(file)
			evictions += 1

func resident_pages() -> int:
	return _pages.size()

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
