extends Node

const Stage := preload("res://addons/yio/stage.tscn")

# Feed the same UTF-16 snapshots as the UI thread without creating a Java view.
class SnapshotReplay extends "res://addons/yio/android_editor.gd":
	func _on_ui(_callback: Callable) -> void: pass

	func attach(stage, field) -> void:
		_stage = weakref(stage)
		_document = stage._document
		_handle = field._handle
		_value = field.value
		_selection = field.selection

var stage
var field
var values: Array = []
var submits: Array = []
var steps: Array = []
var passed := true

func check_step(name_: String, value: String, selection: Vector2i, composition: String, changes: int) -> void:
	stage._advance(0)
	var matches: bool = field.focused and field.value == value and field.selection == selection and field.composition == composition and values.size() == changes and submits.is_empty()
	passed = passed and matches
	steps.append({"step": name_, "focus": field.focused, "value": field.value,
		"selection": [field.selection.x, field.selection.y], "composition": field.composition,
		"values": values.duplicate(), "submitted": submits.duplicate(), "passed": matches})

func _ready() -> void:
	stage = Stage.instantiate()
	stage.page_path = ""
	add_child(stage)
	if not stage.load_page("res://yio/museum/I02.json"):
		get_tree().quit(1)
		return
	field = stage.page_root().find("sample")
	field.value = "😀中\nB"
	field.focus()
	field.selection = Vector2i(7, 4)
	stage._advance(0)
	field.value_changed.connect(func(text): values.append(text))
	field.submitted.connect(func(text): submits.append(text))
	var session := SnapshotReplay.new()
	session.attach(stage, field)
	var no_span := Vector2i(-1, -1)
	session._apply("😀中\nB", Vector2i(3, 3), Vector2i(2, 3), 0)
	check_step("compose-identical-selection", "😀中\nB", Vector2i(7, 4), "中", 0)
	session._apply("😀ni\nB", Vector2i(4, 4), Vector2i(2, 4), 0)
	check_step("preedit", "😀中\nB", Vector2i(7, 4), "ni", 0)
	session._apply("😀\nB", Vector2i(2, 2), no_span, 0)
	check_step("cancel", "😀中\nB", Vector2i(7, 4), "", 0)
	session._apply("😀ni\nB", Vector2i(4, 4), Vector2i(2, 4), 1)
	session._apply("😀你\nB", Vector2i(3, 3), no_span, 1)
	check_step("confirm", "😀你\nB", Vector2i(7, 7), "", 1)
	session._apply("😀你\nB", Vector2i(3, 3), Vector2i(2, 3), 1)
	check_step("mark-committed-word", "😀你\nB", Vector2i(7, 7), "", 1)
	session._apply("😀nin\nB", Vector2i(5, 5), Vector2i(2, 5), 1)
	check_step("reconvert-existing-word", "😀你\nB", Vector2i(7, 7), "nin", 1)
	session._apply("😀\nB", Vector2i(2, 2), no_span, 1)
	check_step("cancel-reconversion", "😀你\nB", Vector2i(7, 7), "", 1)
	session._apply("😀\nB", Vector2i(2, 2), no_span, 2)
	check_step("backspace", "😀\nB", Vector2i(4, 4), "", 2)
	field.value = "Ω"
	session._apply("stale", Vector2i(5, 5), no_span, 2)
	check_step("game-write", "Ω", Vector2i(2, 2), "", 3)
	session.close()
	session._apply("retired", Vector2i(7, 7), no_span, 3)
	check_step("closed", "Ω", Vector2i(2, 2), "", 3)
	print("YIO_ANDROID_MODEL ", JSON.stringify({"passed": passed, "driver": "injected Editable snapshots", "steps": steps}))
	get_tree().quit()
