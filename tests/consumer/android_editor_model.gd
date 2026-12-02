extends Node

const Stage := preload("res://addons/yio/stage.tscn")

# Feed the same UTF-16 snapshots as the UI thread without creating a Java view.
class SnapshotReplay extends "res://addons/yio/android_editor.gd":
	func _on_ui(_callback: Callable) -> void: pass

	func open(stage: Control, document: RefCounted, handle: int) -> void:
		_stage = weakref(stage)
		_document = document
		_handle = handle
		_value = document.editor_value(handle)
		_selection = document.editor_selection(handle)

var stage
var field
var values: Array = []
var submits: Array = []
var steps: Array = []
var passed := true

func check_step(name_: String, value: String, selection: Vector2i, composition: String, changes: int) -> void:
	stage._advance(0)
	var matches: bool = field.focused and field.value == value and field.selection == selection and field.composition == composition and values.size() == changes and submits.is_empty()
	if changes > 0:
		matches = matches and values.back() == value
	passed = passed and matches
	steps.append({"step": name_, "focus": field.focused, "value": field.value,
		"selection": [field.selection.x, field.selection.y], "composition": field.composition,
		"values": values.duplicate(), "submitted": submits.duplicate(), "passed": matches})

func select_all(text: String) -> SnapshotReplay:
	field.value = text
	field.focus()
	field.selection = Vector2i(0, text.to_utf8_buffer().size())
	stage._advance(0)
	values.clear()
	submits.clear()
	var session := SnapshotReplay.new()
	session.open(stage, stage._document, field._handle)
	return session

func test_replacements() -> void:
	var no_span := Vector2i(-1, -1)
	var session := select_all("AB")
	# The pasted text ends in the original value, but replaces the full selection.
	session._apply("你AB", Vector2i(3, 3), no_span, 0)
	check_step("paste-at-maxlength", "你A", Vector2i(4, 4), "", 1)
	session.close()

	field = stage.page_root().find("sample")
	session = select_all("你好")
	session._apply("ni", Vector2i(2, 2), Vector2i(0, 2), 0)
	check_step("preedit-over-greeting", "你好", Vector2i(0, 6), "ni", 0)
	session._apply("你h", Vector2i(2, 2), Vector2i(1, 2), 0)
	check_step("commit-prefix-before-next-span", "你", Vector2i(3, 3), "h", 1)
	session._apply("你", Vector2i(1, 1), no_span, 0)
	check_step("cancel-only-remaining-span", "你", Vector2i(3, 3), "", 1)
	session.close()

func test_submit_before_focus_change() -> void:
	field = stage.page_root().find("limited")
	var memo = stage.page_root().find("sample")
	memo.value = "B"
	memo.selection = Vector2i(1, 1)
	var session := select_all("A")
	var from_single: Array = []
	var from_multi: Array = []
	field.submitted.connect(func(text): from_single.append(text))
	memo.submitted.connect(func(text): from_multi.append(text))
	var input = stage._text_input
	input._open_keyboard(stage, session)
	session.submitted.emit()
	memo.focus()
	stage._advance(0)
	var replacement := SnapshotReplay.new()
	input._open_keyboard(stage, replacement)
	await get_tree().process_frame
	await get_tree().process_frame
	stage._advance(0)
	var matches: bool = (from_single == ["A"] and from_multi.is_empty() and values.is_empty()
		and memo.value == "B" and memo.selection == Vector2i(1, 1) and memo.focused
		and not field.focused and input._android == replacement)
	passed = passed and matches
	steps.append({"step": "submit-before-focus-change", "singleSubmitted": from_single, "multiSubmitted": from_multi,
		"singleFocused": field.focused, "multiFocused": memo.focused, "multiValue": memo.value,
		"multiSelection": [memo.selection.x, memo.selection.y], "newSessionActive": input._android == replacement,
		"changes": values.duplicate(), "passed": matches})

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
	session.open(stage, stage._document, field._handle)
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
	field = stage.page_root().find("limited")
	field.value_changed.connect(func(text): values.append(text))
	field.submitted.connect(func(text): submits.append(text))
	test_replacements()
	await test_submit_before_focus_change()
	print("YIO_ANDROID_MODEL ", JSON.stringify({"passed": passed, "driver": "injected Editable snapshots", "steps": steps}))
	get_tree().quit()
