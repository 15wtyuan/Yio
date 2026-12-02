@tool
extends EditorExportPlugin

const ACTIVE := "res://yio_resources/active.json"
const META := "res://addons/yio/package.json"
const Assets := preload("res://addons/yio/assets.gd")

func _get_name() -> String:
	return "YioResources"

func _export_begin(features: PackedStringArray, _debug: bool, _path: String, _flags: int) -> void:
	var active = JSON.parse_string(FileAccess.get_file_as_string(ACTIVE))
	if not active is Dictionary or not str(active.get("root", "")).begins_with("generations/build-") or ".." in str(active.root):
		get_export_platform().add_message(EditorExportPlatform.EXPORT_MESSAGE_ERROR, "Yio", "Run yio build from the game root WITHOUT a page argument before exporting. Missing or invalid " + ACTIVE)
		return
	var generation := "res://yio_resources/" + str(active.root)
	if not FileAccess.file_exists(generation + "/yio.runtime.json"):
		get_export_platform().add_message(EditorExportPlatform.EXPORT_MESSAGE_ERROR, "Yio", "Rebuild missing resource generation " + generation)
		return
	var generations := {generation: true}
	if DirAccess.dir_exists_absolute("res://yio"):
		var page_error := _collect_page_generations("res://yio", generations, active.root)
		if not page_error.is_empty():
			get_export_platform().add_message(EditorExportPlatform.EXPORT_MESSAGE_ERROR, "Yio", page_error)
			return
	add_file(ACTIVE, FileAccess.get_file_as_bytes(ACTIVE), false)
	add_file(META, FileAccess.get_file_as_bytes(META), false)
	for root: String in generations:
		include_directory(root)
	include_directory("res://yio")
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

func _collect_page_generations(path: String, out: Dictionary, active_root: String) -> String:
	for filename in DirAccess.get_files_at(path):
		if not filename.ends_with(".json"):
			continue
		var source := path.path_join(filename)
		var descriptor = JSON.parse_string(FileAccess.get_file_as_string(source))
		if not descriptor is Dictionary:
			continue
		descriptor = Assets.published_entry(descriptor, active_root)
		if descriptor.get("format") == 3 or not descriptor.has("resource_generation"):
			continue
		var gen = descriptor.resource_generation
		if not gen is String or gen != gen.get_file() or not gen.begins_with("build-") or ".." in gen:
			return "Invalid resource_generation in %s; run yio build from the game root before exporting." % source
		var root := "res://yio_resources/generations/" + str(gen)
		if not FileAccess.file_exists(root + "/yio.runtime.json"):
			return "Missing resource generation %s referenced by %s; run yio build from the game root before exporting." % [root, source]
		out[root] = true
	for child in DirAccess.get_directories_at(path):
		if not child.begins_with("."):
			var err := _collect_page_generations(path.path_join(child), out, active_root)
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
