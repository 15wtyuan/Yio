extends Node

@onready var stage := $Stage
const UI := preload("res://addons/yio/nodes.gd")
var clicks := 0

func _ready() -> void:
	wire_page()

func wire_page() -> void:
	var root: UI.Element = stage.page_root()
	for id: String in ["toggle-wide", "toggle-tall", "toggle-filled", "count", "reset", "open-P04", "open-home"]:
		var button := root.find(id) as UI.ActionButton
		if button:
			button.clicked.connect(_on_button.bind(id))

func _on_button(id: String) -> void:
	match id:
		"toggle-wide", "toggle-tall", "toggle-filled":
			var css_class := id.trim_prefix("toggle-")
			var panel: UI.Element = stage.page_root().find("sample")
			panel.set_class(css_class, not panel.has_class(css_class))
		"count":
			clicks += 1
			(stage.page_root().find("readout") as UI.Text).text = str(clicks)
		"reset", "open-P04", "open-home":
			var page := "home" if id == "open-home" else "P04"
			if stage.load_page("res://yio/museum/%s.json" % page):
				clicks = 0
				wire_page()
