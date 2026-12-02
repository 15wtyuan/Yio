extends Node

@onready var stage := $Stage
var current := "home"
var count := 0
var tall := false

func _ready() -> void:
	stage.activated.connect(_on_button)

func open(page: String) -> void:
	if stage.load_page("res://yio/museum/%s.json" % page):
		current = page
		count = 0
		tall = false

func toggle(id: String, css_class: String) -> void:
	var node = stage.page_root().find(id)
	node.set_class(css_class, not node.has_class(css_class))

func _on_button(id: String) -> void:
	if id.begins_with("open-"):
		open(id.trim_prefix("open-"))
	elif id.begins_with("toggle-"):
		toggle("sample", id.trim_prefix("toggle-"))
	elif id.begins_with("log-"):
		stage.set_text("readout", id.trim_prefix("log-"))
	else:
		match id:
			"reset":
				open(current)
			"variant":
				toggle("sample", "variant")
			"local-override":
				toggle("local", "local")
			"count":
				count += 1
				stage.set_text("readout", str(count))
			"swap-bitmap":
				tall = not tall
				for image: String in ["fill", "contain", "cover"]:
					stage.page_root().find(image).set_image("reference/tall.png" if tall else "reference/wide.png")
			"read-name":
				stage.set_text("detail", "%s / %s" % [stage.element("long-cn").text, stage.element("long-en").text])
