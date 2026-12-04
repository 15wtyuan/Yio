extends RefCounted

# One Android InputConnection per editing session. The stock template's
# GodotEditText turns composing text into delete/key events, losing the span.
signal submitted
signal keyboard_visibility_changed(shown: bool)

class NativeEdit:
	var value: String
	var selection: Vector2i
	var cancelled_buffer: Variant
	var preedit := ""
	var caret_byte := 0
	var span := Vector2i.ZERO
	var context := PackedStringArray()

	func replacement_context() -> PackedStringArray:
		if not context.is_empty():
			return context
		var bytes := value.to_utf8_buffer()
		return PackedStringArray([bytes.slice(0, mini(selection.x, selection.y)).get_string_from_utf8(),
			bytes.slice(maxi(selection.x, selection.y)).get_string_from_utf8()])

# Game-thread state. Deferred UI replies from a retired field cannot edit the next one.
var _stage: WeakRef
var _document: RefCounted
var _handle: int
var _value: String
var _selection: Vector2i
# Committed text on either side of the last native composing span.
var _preedit_context := PackedStringArray()
var _model_revision := 0

# UI accepts Go once. The game thread takes its final buffer before retiring the session,
# even if a focus change closes it before the deferred signal is delivered.
var _go_lock := Mutex.new()
var _retired := false
var _pending_go := {}
var _pending_reads: Array[Dictionary] = []

# Only the Android UI thread accesses the View, watcher and Editable.
var _runtime: Object
var _activity: Object
var _field: Object
var _parent: Object
var _watcher: Object
var _view_compat: Object
var _layout_listener: Object
var _ime_inset: int
var _ime_shown := false
var _connection: Object
var _read: Object
var _posted := false
var _sent_go := false
var _revision := 0

func open(stage: Control, document: RefCounted, handle: int) -> void:
	_stage = weakref(stage)
	_document = document
	_handle = handle
	_value = document.editor_value(handle)
	_selection = document.editor_selection(handle)
	_runtime = Engine.get_singleton("AndroidRuntime")
	_activity = _runtime.getActivity()
	_on_ui(_open.bind(_value, _to_android_selection(), document.node_type(handle)))

func _to_android_selection() -> Vector2i:
	# Yio offsets are UTF-8 bytes. Java selection and spans use UTF-16 code units.
	var bytes := _value.to_utf8_buffer()
	return Vector2i(bytes.slice(0, _selection.x).get_string_from_utf8().to_utf16_buffer().size() >> 1,
		bytes.slice(0, _selection.y).get_string_from_utf8().to_utf16_buffer().size() >> 1)

func _from_android_selection(utf16: PackedByteArray, selection: Vector2i) -> Vector2i:
	return Vector2i(utf16.slice(0, maxi(0, selection.x) * 2).get_string_from_utf16().to_utf8_buffer().size(),
		utf16.slice(0, maxi(0, selection.y) * 2).get_string_from_utf16().to_utf8_buffer().size())

func sync_model() -> void:
	if _value != _document.editor_value(_handle) or _selection != _document.editor_selection(_handle):
		_reset_from_model()

func _reset_from_model() -> void:
	_value = _document.editor_value(_handle)
	_selection = _document.editor_selection(_handle)
	_document.write_composition(_handle, "", 0)
	_preedit_context.clear()
	_model_revision += 1
	_on_ui(_set_text.bind(_value, _to_android_selection(), _model_revision))

func _baseline() -> NativeEdit:
	var base := NativeEdit.new()
	base.value = _value
	base.selection = _selection
	base.context = _preedit_context
	return base

func _replacement(text: String, context: PackedStringArray) -> Dictionary:
	if text == _value:
		return {"range": Vector2i(-1, -1), "text": ""}
	var start := context[0].length()
	var old_end := _value.length() - context[1].length()
	var end := text.length() - context[1].length()
	# A paste may repeat selected characters. maxlength must see the whole selected
	# range. Fall back to a text diff for edits outside it (e.g. surrounding deletion).
	if end < start or not text.begins_with(context[0]) or not text.ends_with(context[1]):
		start = 0
		old_end = _value.length()
		end = text.length()
		while start < mini(end, old_end) and text[start] == _value[start]:
			start += 1
		while old_end > start and end > start and _value[old_end - 1] == text[end - 1]:
			old_end -= 1
			end -= 1
	return {"range": Vector2i(_value.left(start).to_utf8_buffer().size(), _value.left(old_end).to_utf8_buffer().size()),
		"text": text.substr(start, end - start)}

# Separate confirmed text from the native composing span before either a change or Go.
func _decode(text: String, selection: Vector2i, composing: Vector2i, base: NativeEdit) -> NativeEdit:
	var edit := NativeEdit.new()
	edit.value = base.value
	edit.selection = base.selection
	var context := base.replacement_context()
	var utf16 := text.to_utf16_buffer()
	var continuing := not base.context.is_empty()
	if composing.x >= 0 and composing.y > composing.x:
		# LatinIME marks an already committed word for suggestions with setComposingRegion.
		# A selected replacement or an ongoing composition still belongs to the IME.
		if not continuing and text == base.value and base.selection.x == base.selection.y:
			edit.selection = _from_android_selection(utf16, selection)
			return edit
		var left := utf16.slice(0, composing.x * 2).get_string_from_utf16()
		var right := utf16.slice(composing.y * 2).get_string_from_utf16()
		edit.preedit = utf16.slice(composing.x * 2, composing.y * 2).get_string_from_utf16()
		# Text newly outside the previous span is committed, even if it matches part
		# of the original selection. Only the remaining span is still provisional.
		var grew := (left != context[0] or right != context[1]) and left.begins_with(context[0]) and right.ends_with(context[1])
		var partial_commit := grew and (continuing or text != base.value)
		var covers_original := base.value.length() >= left.length() + right.length() and base.value.begins_with(left) and base.value.ends_with(right)
		var start := left.to_utf8_buffer().size()
		if partial_commit or not covers_original:
			edit.value = left + right
			edit.selection = Vector2i(start, start)
		edit.span = Vector2i(start, edit.value.to_utf8_buffer().size() - right.to_utf8_buffer().size())
		var caret := clampi(selection.y, composing.x, composing.y)
		edit.caret_byte = utf16.slice(composing.x * 2, caret * 2).get_string_from_utf16().to_utf8_buffer().size()
		edit.context = PackedStringArray([left, right])
	elif (continuing and text == context[0] + context[1]) or (base.cancelled_buffer != null and text == base.cancelled_buffer):
		# The watcher and Go may both read the buffer left by removing the same span.
		edit.cancelled_buffer = text
	else:
		edit.value = text
		edit.selection = _from_android_selection(utf16, selection)
	return edit

func _apply(text: String, selection: Vector2i, composing: Vector2i, revision: int) -> void:
	if not _document or revision != _model_revision or _document.focused_editor() != _handle:
		return
	sync_model()
	if revision != _model_revision:
		return
	var base := _baseline()
	var edit := _decode(text, selection, composing, base)
	if edit.cancelled_buffer != null:
		_reset_from_model()
		return
	if edit.value != _value:
		var change := _replacement(edit.value, base.replacement_context())
		_document.write_selection(_handle, change.range)
		_stage.get_ref().assets.prepare_text(_document, change.text)
		_document.replace_editor_selection(_handle, change.text)
		_value = _document.editor_value(_handle)
		if _value != edit.value:
			_reset_from_model()
			return
	_selection = edit.selection
	_document.write_selection(_handle, _selection)
	_preedit_context = edit.context
	if not edit.preedit.is_empty():
		_stage.get_ref().assets.prepare_text(_document, edit.preedit)
		_document.write_ranged_composition(_handle, edit.preedit, edit.caret_byte, edit.span)

func _finish_pending(reads: Array[Dictionary], go: Dictionary) -> void:
	var stage = _stage.get_ref()
	if not stage or stage._document != _document:
		return
	var submit := not go.is_empty()
	if (submit and go.revision != _model_revision) or _value != _document.editor_value(_handle) or _selection != _document.editor_selection(_handle):
		if submit:
			# The game replaced the native baseline. Go still belongs to this field.
			_document.finish_editor(_handle, Vector2i(-1, -1), "", true)
		return
	if submit:
		reads.append(go)
	var base := _baseline()
	var edit := base
	for snapshot in reads:
		if snapshot.revision == _model_revision:
			edit = _decode(snapshot.text, snapshot.selection, snapshot.composing, edit)
	if edit == base:
		return
	var change := _replacement(edit.value, base.replacement_context())
	stage.assets.prepare_text(_document, change.text)
	if _document.finish_editor(_handle, change.range, change.text, submit) and _document.editor_value(_handle) == edit.value:
		_document.write_selection(_handle, edit.selection)

func _on_ui(callback: Callable) -> void:
	# A bound method alone does not retain a RefCounted after the stage retires it.
	var keep_alive := func(_session: RefCounted, work: Callable): work.call()
	_activity.runOnUiThread(_runtime.createRunnableFromGodotCallable(keep_alive.bind(self, callback)))

func _open(text: String, selection: Vector2i, kind: String) -> void:
	_parent = _activity.findViewById(16908290) # android.R.id.content
	_field = JavaClassWrapper.wrap("android.widget.EditText").EditText(_activity)
	var input_type = JavaClassWrapper.wrap("android.text.InputType")
	var ime = JavaClassWrapper.wrap("android.view.inputmethod.EditorInfo")
	var multi := kind == "TextArea"
	_field.setSingleLine(not multi)
	if multi:
		_field.setInputType(input_type.TYPE_CLASS_TEXT | input_type.TYPE_TEXT_FLAG_MULTI_LINE)
	elif kind == "NumberField":
		_field.setInputType(input_type.TYPE_CLASS_NUMBER | input_type.TYPE_NUMBER_FLAG_SIGNED | input_type.TYPE_NUMBER_FLAG_DECIMAL)
	# TextView dispatches IME_ACTION_GO as an Enter key pair. Its editor-action
	# listener receives a null KeyEvent on soft Done which Godot 4.7 cannot marshal.
	_field.setImeOptions(ime.IME_FLAG_NO_EXTRACT_UI | (ime.IME_ACTION_NONE if multi else ime.IME_ACTION_GO))
	_field.setAlpha(0.0)
	_field.setFocusableInTouchMode(true)
	_connection = JavaClassWrapper.wrap("android.view.inputmethod.BaseInputConnection")
	_watcher = JavaClassWrapper.create_proxy(self, ["android.text.TextWatcher", "android.text.SpanWatcher"])
	_read = _runtime.createRunnableFromGodotCallable(_snapshot)
	_set_text(text, selection, 0)
	if not multi:
		_field.setOnKeyListener(JavaClassWrapper.create_sam_callback("android.view.View$OnKeyListener", _single_line_key))
	_parent.addView(_field, 1, 1)
	_view_compat = JavaClassWrapper.wrap("androidx.core.view.ViewCompat")
	_ime_inset = JavaClassWrapper.wrap("androidx.core.view.WindowInsetsCompat$Type").ime()
	# Godot can consume insets on the decor view before they reach our EditText.
	_layout_listener = JavaClassWrapper.create_sam_callback("android.view.ViewTreeObserver$OnGlobalLayoutListener", _read_insets)
	_field.getViewTreeObserver().addOnGlobalLayoutListener(_layout_listener)
	_field.requestFocus()
	_activity.getSystemService("input_method").showSoftInput(_field, 0)
	_read_insets()

func _read_insets() -> void:
	if not _field:
		return
	var insets = _view_compat.getRootWindowInsets(_field)
	if not insets:
		return
	var shown: bool = insets.isVisible(_ime_inset)
	if shown != _ime_shown:
		_ime_shown = shown
		keyboard_visibility_changed.emit(shown)

func _set_text(text: String, selection: Vector2i, revision: int) -> void:
	if not _field:
		return
	_revision = revision
	# EditText overrides the two-argument overload; JavaClassWrapper resolves it on that class.
	var editable = JavaClassWrapper.wrap("android.widget.TextView$BufferType").valueOf("EDITABLE")
	_field.setText(text, editable)
	var buffer = _field.getEditableText()
	_field.setSelection(selection.x, selection.y)
	# SpanWatcher also wakes on finishComposingText with no character changes.
	buffer.setSpan(_watcher, 0, buffer.length(), 0x12) # SPAN_INCLUSIVE_INCLUSIVE

func close() -> void:
	_go_lock.lock()
	_retired = true
	var go := _pending_go
	var reads := _pending_reads
	_pending_go = {}
	_pending_reads = []
	_go_lock.unlock()
	if not reads.is_empty() or not go.is_empty():
		_finish_pending(reads, go)
	_document = null
	_on_ui(_close)

func _close() -> void:
	if not _field:
		return
	_field.getViewTreeObserver().removeOnGlobalLayoutListener(_layout_listener)
	_layout_listener = null
	var restore_game_focus: bool = _field.hasFocus() or not _activity.hasWindowFocus()
	_parent.removeView(_field)
	# Focus traversal can pick the template's GodotEditText and reopen its IME on resume.
	# Return to the same surface used by Godot's own keyboard close handler, without Android's
	# API 26+ default focus highlight dimming the whole render view after key input.
	if restore_game_focus:
		var render_view = _activity.getGodot().getRenderView().getView()
		if JavaClassWrapper.wrap("android.os.Build$VERSION").SDK_INT >= 26:
			render_view.setDefaultFocusHighlightEnabled(false)
		render_view.requestFocus()
	_activity.getSystemService("input_method").hideSoftInputFromWindow(_parent.getWindowToken(), 0)
	_field.getEditableText().removeSpan(_watcher)
	_field.removeCallbacks(_read)
	_field = null
	_read = null
	_watcher = null

func _single_line_key(_view, code: int, key) -> bool:
	if code not in [66, 160]: # KEYCODE_ENTER, KEYCODE_NUMPAD_ENTER
		return false
	# TextView also offers the release to this listener. Letting it through
	# advances focus to the template's other EditText and reopens the IME there.
	if key.getAction() != 0 or key.getRepeatCount() != 0 or _sent_go:
		return true
	_snapshot(true)
	return true

func _schedule_read() -> void:
	if _field and not _posted and not _sent_go:
		_posted = true
		_field.post(_read)

func _snapshot(go := false) -> void:
	_posted = false
	if not _field or _sent_go:
		return
	var buffer = _field.getEditableText()
	var composing := Vector2i(_connection.getComposingSpanStart(buffer), _connection.getComposingSpanEnd(buffer))
	var selection := Vector2i(_field.getSelectionStart(), _field.getSelectionEnd())
	var snapshot := {"text": buffer.toString(), "selection": selection, "composing": composing, "revision": _revision}
	_go_lock.lock()
	if _retired:
		_go_lock.unlock()
		return
	var schedule_read := _pending_reads.is_empty()
	if go:
		_sent_go = true
		_pending_go = snapshot
	else:
		_pending_reads.append(snapshot)
	_go_lock.unlock()
	if go:
		submitted.emit()
	elif schedule_read:
		_drain.call_deferred()

func _drain() -> void:
	if not _document or _document.focused_editor() != _handle:
		return
	_go_lock.lock()
	var reads: Array[Dictionary] = []
	if _pending_go.is_empty():
		reads = _pending_reads
		_pending_reads = []
	_go_lock.unlock()
	for snapshot in reads:
		_apply(snapshot.text, snapshot.selection, snapshot.composing, snapshot.revision)

# Android calls these on its UI thread. One posted read sees the complete
# InputConnection edit, including selection and spans updated after the text.
func beforeTextChanged(_s, _start, _count, _after) -> void: pass
func onTextChanged(_s, _start, _before, _count) -> void: pass
func afterTextChanged(_s) -> void: _schedule_read()
func onSpanAdded(_s, _span, _start, _end) -> void: _schedule_read()
func onSpanRemoved(_s, _span, _start, _end) -> void: _schedule_read()
func onSpanChanged(_s, _span, _old_start, _old_end, _start, _end) -> void: _schedule_read()
