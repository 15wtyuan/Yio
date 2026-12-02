extends Node

const UI := preload("res://addons/yio/nodes.gd")
@onready var stage := $Stage
var page: UI.Element
var button: UI.ActionButton
var inventory := 0
var retired_clicks := 0

func _ready() -> void:
	Open()

func Open() -> void:
	if not stage.load_page("res://yio/main.json"):
		return
	page = stage.page_root()
	button = page.find("collect")
	var count := page.find("count") as UI.Text
	var owner := page
	var collect := func():
		if not owner.is_live():
			retired_clicks += 1
		button.set_class("selected", not button.has_class("selected"))
		inventory += 1
		count.text = "Items " + str(inventory)
	button.clicked.connect(collect)
	button.clicked.disconnect(collect)
	button.clicked.connect(collect)

func Close() -> void:
	stage.close_page()

func Clicks() -> int:
	return inventory

func RetiredClicks() -> int:
	return retired_clicks

func Released() -> bool:
	return not page.is_live() and not button.is_live()

func Label() -> String:
	return (page.find("count") as UI.Text).text

func Selected() -> bool:
	return button.has_class("selected")

func Point() -> Vector2:
	return stage.design_to_local(button.rect.get_center())
