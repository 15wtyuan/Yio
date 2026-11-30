extends Node

@onready var stage := $Stage
var clicks := 0

func _ready() -> void:
	stage.activated.connect(_on_button)

func _on_button(id: String) -> void:
	match id:
		"toggle-wide", "toggle-tall", "toggle-filled":
			var css_class := id.trim_prefix("toggle-")
			var panel: Dictionary = stage.element("sample")
			stage.set_class("sample", css_class, css_class not in panel.classes)
		"count":
			clicks += 1
			stage.set_text("readout", str(clicks))
		"reset", "open-P04", "open-home":
			var page := "home" if id == "open-home" else "P04"
			if stage.load_page("res://yio/museum/%s.json" % page):
				clicks = 0
