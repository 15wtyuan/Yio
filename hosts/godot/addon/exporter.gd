@tool
extends EditorExportPlugin

const ACTIVE := "res://yio_resources/active.json"
const META := "res://addons/yio/package.json"
const Assets := preload("res://addons/yio/assets.gd")

func _get_name() -> String:
	return "YioResources"

func _export_begin(features: PackedStringArray, _debug: bool, _path: String, _flags: int) -> void:
	var active_bytes := FileAccess.get_file_as_bytes(ACTIVE)
	var active = JSON.parse_string(active_bytes.get_string_from_utf8())
	if not active is Dictionary or not str(active.get("root", "")).begins_with("generations/build-") or ".." in str(active.root):
		get_export_platform().add_message(EditorExportPlatform.EXPORT_MESSAGE_ERROR, "Yio", "Run yio build from the game root WITHOUT a page argument before exporting. Missing or invalid " + ACTIVE)
		return
	var generation := "res://yio_resources/" + str(active.root)
	var catalog = JSON.parse_string(FileAccess.get_file_as_string(generation + "/yio.runtime.json"))
	if not catalog is Dictionary or not catalog.get("pages", {}) is Dictionary:
		get_export_platform().add_message(EditorExportPlatform.EXPORT_MESSAGE_ERROR, "Yio", "Rebuild missing or invalid resource generation " + generation)
		return
	var generations := {generation: true}
	var files := {}
	if DirAccess.dir_exists_absolute("res://yio"):
		var page_error := _collect_page_files("res://yio", files, generations, active.root, catalog.get("pages", {}))
		if not page_error.is_empty():
			get_export_platform().add_message(EditorExportPlatform.EXPORT_MESSAGE_ERROR, "Yio", page_error)
			return
	add_file(ACTIVE, active_bytes, false)
	add_file(META, FileAccess.get_file_as_bytes(META), false)
	for root: String in generations:
		include_directory(root)
	for source: String in files:
		add_file(source, FileAccess.get_file_as_bytes(source) if files[source] == null else files[source], false)
	if DirAccess.dir_exists_absolute("res://addons/yio/dotnet"):
		if "android" in features:
			var android_abis := {"arm64": "arm64-v8a", "x86_64": "x86_64"}
			for arch in ["arm32", "arm64", "x86_32", "x86_64"]:
				if arch not in features:
					continue
				if arch not in android_abis:
					get_export_platform().add_message(EditorExportPlatform.EXPORT_MESSAGE_ERROR, "Yio", "Unsupported Android architecture: " + arch)
					return
				var library := "res://addons/yio/bin/android/%s/libyio_ffi_c.so" % android_abis[arch]
				if not FileAccess.file_exists(library):
					get_export_platform().add_message(EditorExportPlatform.EXPORT_MESSAGE_ERROR, "Yio", "Build the Android runtime for " + arch + ": " + library)
					return
				add_shared_object(library, PackedStringArray([arch]), "")
			return
		var native_file := "yio_ffi_c.dll" if "windows" in features else "libyio_ffi_c.so"
		var native_path := "res://addons/yio/bin/" + native_file
		if not FileAccess.file_exists(native_path):
			get_export_platform().add_message(EditorExportPlatform.EXPORT_MESSAGE_ERROR, "Yio", "Install the matching target runtime with yio upgrade: " + native_path)
			return
		add_shared_object(native_path, PackedStringArray(), "")

func _export_file(path: String, _type: String, _features: PackedStringArray) -> void:
	# _export_begin includes these as raw bytes even for selected-scene exports.
	# A second copy from Godot's resource scan makes the standard APK unsignable.
	if path == META or path.begins_with("res://yio/") or path.begins_with("res://yio_resources/"):
		skip()

func _collect_page_files(path: String, files: Dictionary, generations: Dictionary, active_root: String, pages: Dictionary) -> String:
	for filename in DirAccess.get_files_at(path):
		# Compatibility binaries are included only through their live descriptor.
		if filename.begins_with(".") or filename.ends_with(".import") or filename.ends_with(".uid") or filename.ends_with(".pkg.bin"):
			continue
		var source := path.path_join(filename)
		if not filename.ends_with(".json"):
			files[source] = null
			continue
		var bytes := FileAccess.get_file_as_bytes(source)
		var descriptor = JSON.parse_string(bytes.get_string_from_utf8())
		if not descriptor is Dictionary:
			files[source] = bytes
			continue
		if descriptor.has("previous") and descriptor.get("format") == 3:
			descriptor = Assets.published_entry(descriptor, active_root)
			descriptor.erase("previous")
			descriptor.erase("previous_active")
			bytes = JSON.stringify(descriptor).to_utf8_buffer()
		if descriptor.get("format") == 3:
			if descriptor.get("template") not in pages.get(descriptor.get("package", "main"), []):
				continue
		else:
			if descriptor.has("resource_generation"):
				var gen = descriptor.resource_generation
				if not gen is String or gen != gen.get_file() or not gen.begins_with("build-") or ".." in gen:
					return "Invalid resource_generation in %s; run yio build from the game root before exporting." % source
				var root := "res://yio_resources/generations/" + str(gen)
				if not FileAccess.file_exists(root + "/yio.runtime.json"):
					return "Missing resource generation %s referenced by %s; run yio build from the game root before exporting." % [root, source]
				generations[root] = true
			var binary = descriptor.get("binary")
			if binary is String and binary == binary.get_file() and binary.ends_with(".pkg.bin") and FileAccess.file_exists(path.path_join(binary)):
				files[path.path_join(binary)] = null
		files[source] = bytes
	for child in DirAccess.get_directories_at(path):
		if not child.begins_with("."):
			var err := _collect_page_files(path.path_join(child), files, generations, active_root, pages)
			if not err.is_empty():
				return err
	return ""

func include_directory(path: String) -> void:
	for filename in DirAccess.get_files_at(path):
		if not filename.begins_with(".") and not filename.ends_with(".import") and not filename.ends_with(".uid"):
			var source := path.path_join(filename)
			add_file(source, FileAccess.get_file_as_bytes(source), false)
	for child in DirAccess.get_directories_at(path):
		if not child.begins_with("."):
			include_directory(path.path_join(child))
