extends Node

const VisualPages := preload("res://visual_pages.gd")
@onready var stage := $Stage
var current := "home"
var count := 0
var bindings: VisualPages

func _ready() -> void:
	stage.activated.connect(_on_button)

func open(page: String) -> void:
	if stage.load_page("res://yio/museum/%s.json" % page):
		current = page
		count = 0
		bindings = VisualPages.new(stage, page)

func _on_button(id: String) -> void:
	if id.begins_with("open-"):
		open(id.trim_prefix("open-"))
	elif id.begins_with("toggle-"):
		stage.page_root().find("sample").classes.toggle(id.trim_prefix("toggle-"))
	elif id.begins_with("log-"):
		stage.set_text("readout", id.trim_prefix("log-"))
	else:
		match id:
			"reset":
				open(current)
			"variant":
				stage.page_root().find("sample").classes.toggle("variant")
			"count":
				count += 1
				stage.set_text("readout", str(count))
