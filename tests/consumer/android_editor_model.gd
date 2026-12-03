extends Node

const Stage := preload("res://addons/yio/stage.tscn")
enum Reopen { NONE, SAME_FIELD, OTHER_FIELD }

# Feed the same UTF-16 snapshots as the UI thread without creating a Java view.
class SnapshotReplay extends "res://addons/yio/android_editor.gd":
	func _on_ui(_callback: Callable) -> void: pass

	func open(stage: Control, document: RefCounted, handle: int) -> void:
		_stage = weakref(stage)
		_document = document
		_handle = handle
		_value = document.editor_value(handle)
		_selection = document.editor_selection(handle)

	func read_visibility(shown: bool) -> void:
		if not _view_compat:
			_field = RefCounted.new()
			_view_compat = ImeInsets.new()
		_view_compat.visible = shown
		_read_insets()

# The key listener reads these Android methods synchronously on the UI thread.
class NativeText extends RefCounted:
	var text: String
	var composing: Vector2i

	func _init(contents: String, span: Vector2i) -> void:
		text = contents
		composing = span

	func getEditableText() -> RefCounted: return self
	func toString() -> String: return text
	func getSelectionStart() -> int: return text.to_utf16_buffer().size() >> 1
	func getSelectionEnd() -> int: return getSelectionStart()
	func getComposingSpanStart(_buffer) -> int: return composing.x
	func getComposingSpanEnd(_buffer) -> int: return composing.y

class EnterDown extends RefCounted:
	func getAction() -> int: return 0
	func getRepeatCount() -> int: return 0

class ImeInsets extends RefCounted:
	var visible: bool

	func getRootWindowInsets(_view: Object) -> RefCounted: return self
	func isVisible(_type: int) -> bool: return visible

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

func open_native(native: NativeText) -> SnapshotReplay:
	var session := SnapshotReplay.new()
	stage._text_input._open_keyboard(stage, session)
	session._field = native
	session._connection = native
	return session

func press_go(native_text: String, composing := Vector2i(-1, -1), pending_watcher := false) -> bool:
	var session := open_native(NativeText.new(native_text, composing))
	if pending_watcher:
		session._snapshot()
	return session._single_line_key(session._field, 66, EnterDown.new())

func test_native_submit(step: String, native_text: String, reopen: Reopen,
		accepted := "A你", composing := Vector2i(-1, -1)) -> void:
	field = stage.page_root().find("limited")
	var memo = stage.page_root().find("sample")
	field.value = "A"
	field.focus()
	field.selection = Vector2i(1, 1)
	memo.value = "B"
	memo.selection = Vector2i(1, 1)
	stage._advance(0)
	var events: Array = []
	var single_change := func(text): events.append(["limited", "value_changed", text])
	var single_submit := func(text): events.append(["limited", "submitted", text])
	var multi_change := func(text): events.append(["sample", "value_changed", text])
	var multi_submit := func(text): events.append(["sample", "submitted", text])
	field.value_changed.connect(single_change)
	field.submitted.connect(single_submit)
	memo.value_changed.connect(multi_change)
	memo.submitted.connect(multi_submit)
	var input = stage._text_input
	var pending_watcher := reopen == Reopen.NONE and composing.x < 0
	var handled := press_go(native_text, composing, pending_watcher)
	var replacement: SnapshotReplay
	var switch_focus := reopen == Reopen.OTHER_FIELD
	if switch_focus:
		memo.focus()
		stage._advance(0)
	if reopen != Reopen.NONE:
		replacement = SnapshotReplay.new()
		input._open_keyboard(stage, replacement)
	await get_tree().process_frame
	await get_tree().process_frame
	stage._advance(0)
	field.value_changed.disconnect(single_change)
	field.submitted.disconnect(single_submit)
	memo.value_changed.disconnect(multi_change)
	memo.submitted.disconnect(multi_submit)
	var expected_events: Array = []
	if accepted != "A":
		expected_events.append(["limited", "value_changed", accepted])
	expected_events.append(["limited", "submitted", accepted])
	var caret := accepted.to_utf8_buffer().size()
	var matches: bool = (handled and events == expected_events
		and field.value == accepted and field.selection == Vector2i(caret, caret) and field.composition == ""
		and memo.value == "B" and memo.selection == Vector2i(1, 1) and memo.composition == ""
		and field.focused != switch_focus and memo.focused == switch_focus and input._android == replacement)
	passed = passed and matches
	steps.append({"step": step, "nativeText": native_text, "nativeSpan": [composing.x, composing.y],
		"pendingWatcher": pending_watcher, "handled": handled, "events": events,
		"singleFocused": field.focused, "singleValue": field.value, "singleSelection": [field.selection.x, field.selection.y],
		"singleComposition": field.composition, "multiFocused": memo.focused, "multiValue": memo.value,
		"multiSelection": [memo.selection.x, memo.selection.y], "multiComposition": memo.composition,
		"sessionMatches": input._android == replacement, "passed": matches})

func test_pending_cancel(partial_commit: bool, watcher_read := false) -> void:
	var memo = stage.page_root().find("sample")
	field.value = "A旧"
	field.focus()
	field.selection = Vector2i(1, 4)
	stage._advance(0)
	values.clear()
	submits.clear()
	var native := NativeText.new("Ani", Vector2i(1, 3))
	var session := open_native(native)
	session._snapshot()
	if partial_commit:
		native.text = "A你h"
		native.composing = Vector2i(2, 3)
		session._snapshot()
	native.text = "A你" if partial_commit else "A"
	native.composing = Vector2i(-1, -1)
	if watcher_read:
		session._snapshot()
	var handled := session._single_line_key(native, 66, EnterDown.new())
	memo.focus()
	stage._advance(0)
	var replacement := SnapshotReplay.new()
	stage._text_input._open_keyboard(stage, replacement)
	await get_tree().process_frame
	await get_tree().process_frame
	stage._advance(0)
	var accepted := "A你" if partial_commit else "A旧"
	var selection := Vector2i(4, 4) if partial_commit else Vector2i(1, 4)
	var expected_changes: Array = [accepted] if partial_commit else []
	var matches: bool = (handled and field.value == accepted and field.selection == selection and field.composition == ""
		and values == expected_changes and submits == [accepted] and memo.focused and stage._text_input._android == replacement)
	passed = passed and matches
	var step := "go-after-partial-commit-and-cancel" if partial_commit else "go-after-cancelled-selection"
	if watcher_read:
		step += "-already-read"
	steps.append({"step": step, "nativeText": native.text, "field": field.value, "selection": [field.selection.x, field.selection.y],
		"composition": field.composition, "sampleFocused": memo.focused, "newSessionActive": stage._text_input._android == replacement,
		"values": values.duplicate(), "submitted": submits.duplicate(), "passed": matches})

func test_watcher_blur(step: String, native: NativeText, accepted: String, multiline := false, game_write := "") -> void:
	var single = stage.page_root().find("limited")
	var multi = stage.page_root().find("sample")
	var source = multi if multiline else single
	var next = single if multiline else multi
	source.value = "A"
	source.focus()
	source.selection = Vector2i(1, 1)
	next.value = "B"
	stage._advance(0)
	var changes: Array = []
	var sent: Array = []
	var on_change := func(text): changes.append(text)
	var on_submit := func(text): sent.append(text)
	source.value_changed.connect(on_change)
	source.submitted.connect(on_submit)
	var session := open_native(native)
	session._snapshot()
	if not game_write.is_empty():
		source.value = game_write
	next.focus()
	stage._advance(0)
	var replacement := open_native(NativeText.new("B", Vector2i(-1, -1)))
	await get_tree().process_frame
	stage._advance(0)
	source.value_changed.disconnect(on_change)
	source.submitted.disconnect(on_submit)
	var expected: Array = [] if accepted == "A" else [accepted]
	var matches: bool = (source.value == accepted and source.composition == "" and changes == expected and sent.is_empty()
		and next.value == "B" and next.focused and stage._text_input._android == replacement)
	passed = passed and matches
	steps.append({"step": step, "value": source.value, "changes": changes, "submitted": sent, "passed": matches})

func test_game_write_after_submit() -> void:
	field.value = "A"
	field.focus()
	field.selection = Vector2i(1, 1)
	stage._advance(0)
	var events: Array = []
	var on_change := func(text): events.append(["value_changed", text])
	var on_submit := func(text): events.append(["submitted", text])
	field.value_changed.connect(on_change)
	field.submitted.connect(on_submit)
	var handled := press_go("A你", Vector2i(-1, -1), true)
	# Queue a game write after Go's deferred handler, before the stage drains its events.
	field.set_deferred("value", "改")
	await get_tree().process_frame
	await get_tree().process_frame
	stage._advance(0)
	field.value_changed.disconnect(on_change)
	field.submitted.disconnect(on_submit)
	var matches: bool = handled and field.value == "改" and events == [["value_changed", "A你"], ["submitted", "A你"], ["value_changed", "改"]]
	passed = passed and matches
	steps.append({"step": "game-write-after-native-submit", "handled": handled, "field": field.value, "events": events, "passed": matches})

func test_keyboard_visibility() -> void:
	var input = stage._text_input
	var first := SnapshotReplay.new()
	input._open_keyboard(stage, first)
	first.keyboard_visibility_changed.emit(false)
	await get_tree().process_frame
	var opening: bool = input._android == first and not input._keyboard_visible
	first.read_visibility(true)
	await get_tree().process_frame
	var height := DisplayServer.virtual_keyboard_get_height()
	var offset: Vector2 = input.keyboard_offset(stage, Transform2D.IDENTITY)
	var visible_at_zero: bool = height == 0 and offset == Vector2.ZERO and input._android == first and input._keyboard_visible
	var second := SnapshotReplay.new()
	input._open_keyboard(stage, second)
	second.read_visibility(true)
	# A callback from the first EditText can arrive while its successor owns the keyboard.
	first.read_visibility(false)
	await get_tree().process_frame
	var kept_new: bool = input._android == second and input._keyboard_visible
	second.read_visibility(false)
	await get_tree().process_frame
	var closed: bool = input._android == null and not input._keyboard_visible
	var matches: bool = opening and visible_at_zero and kept_new and closed
	passed = passed and matches
	steps.append({"step": "keyboard-visibility-by-session", "openingAfterHidden": opening, "rawHeight": height,
		"visibleAtZeroHeight": visible_at_zero, "survivedOldHide": kept_new, "closedOnCurrentHide": closed, "passed": matches})

func _ready() -> void:
	if stage == null:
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
	await test_native_submit("native-submit", "A你", Reopen.NONE)
	await test_native_submit("native-submit-before-focus-change", "A你", Reopen.OTHER_FIELD)
	await test_native_submit("native-submit-at-maxlength-before-focus-change", "A你B", Reopen.OTHER_FIELD)
	await test_native_submit("native-submit-before-reopening-same-field", "A你", Reopen.SAME_FIELD)
	await test_native_submit("native-submit-with-unconfirmed-pinyin", "Ani", Reopen.NONE, "A", Vector2i(1, 3))
	await test_pending_cancel(false)
	await test_pending_cancel(true)
	await test_pending_cancel(false, true)
	await test_pending_cancel(true, true)
	await test_watcher_blur("watcher-commit-then-blur", NativeText.new("A你", no_span), "A你")
	await test_watcher_blur("multiline-watcher-commit-then-blur", NativeText.new("A\n你", no_span), "A\n你", true)
	await test_watcher_blur("watcher-preedit-then-blur", NativeText.new("Ani", Vector2i(1, 3)), "A")
	await test_watcher_blur("watcher-before-game-write-and-blur", NativeText.new("A你", no_span), "改", false, "改")
	await test_game_write_after_submit()
	await test_keyboard_visibility()
	print("YIO_ANDROID_MODEL ", JSON.stringify({"passed": passed, "driver": "injected Editable snapshots", "steps": steps}))
	get_tree().quit()
