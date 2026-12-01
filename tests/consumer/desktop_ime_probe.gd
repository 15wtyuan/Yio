extends "res://input_probe.gd"

var reference := LineEdit.new()
var focus_transitions: Array[String] = []

func _ready() -> void:
	super()
	add_child(reference)
	reference.position = Vector2(8, 8)
	reference.size = Vector2(160, 32)
	get_window().focus_entered.connect(func(): focus_transitions.append("window in"))
	get_window().focus_exited.connect(func(): focus_transitions.append("window out"))
	stage.focus_entered.connect(func(): focus_transitions.append("stage in"))
	stage.focus_exited.connect(func(): focus_transitions.append("stage out"))

func snapshot() -> Dictionary:
	var result := super()
	result.platform = {
		"hasIme": DisplayServer.has_feature(DisplayServer.FEATURE_IME),
		"windowFocus": get_window().has_focus(),
		"stageFocus": stage.has_focus(),
		"windowFocusedNotification": stage._text_input._window_focused,
		"hostImeActive": stage._text_input._ime_active,
		"hostEditing": stage._text_input._editing,
		"rustEditor": stage._document.focused_editor(),
		"referenceFocus": reference.has_focus(),
		"referenceText": reference.text,
		"focusTransitions": focus_transitions.duplicate(),
	}
	return result
