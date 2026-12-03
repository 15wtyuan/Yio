extends Node

const UI := preload("res://addons/yio/nodes.gd")
@onready var stage := $Stage
var page: UI.YioContainer
var button: UI.ActionButton
var inventory := 0
var retired_clicks := 0
var reopen := false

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
		if reopen:
			reopen = false
			Open()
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

func ReopenOnClick() -> void:
	reopen = true

func EditNodes() -> Dictionary:
	button.classes.replace("selected", "confirmed")
	var replaced := not button.has_class("selected") and page.query("button.confirmed") == [button]
	button.dispose()
	button.dispose()
	var removed := button.is_disposed and page.find("collect") == null
	var count := page.find("count")
	page.text_content = "Inventory closed"
	return {"class_replaced": replaced, "button_disposed": removed,
		"label_disposed": count.is_disposed, "text": page.text_content}

func OpenEditor() -> bool:
	page = stage.instantiate_page("main", "editor")
	var rich := page.find("rich") as UI.Text
	var emphasis := rich.find("emphasis")
	rich.text = "Updated"
	return emphasis.is_disposed and rich.text == "Updated"

func Point() -> Vector2:
	return stage.design_to_viewport(button.rect.get_center())
