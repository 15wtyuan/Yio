extends Node

const UI := preload("res://addons/yio/nodes.gd")
const PAGE := "res://yio/expedition/camp.json"

var depots := {
	"ridge": {"name": "Ridge camp", "stock": 42, "quantity": 2, "goods": ["Rations", "Lamp oil", "Rope"]},
	"marsh": {"name": "Marsh camp", "stock": 30, "quantity": 3, "goods": ["Water", "Bandages", "Repellent"]},
}
var panels: Dictionary[String, UI.Element] = {}

func _ready() -> void:
	for dock: String in depots:
		var orders: Array[String] = []
		for day in range(1, 15):
			for goods: String in depots[dock].goods:
				orders.append("Day %d / %s" % [day, goods])
		depots[dock].orders = orders
		mount_depot(dock)

func reopen() -> void:
	if $Stage.load_page(PAGE):
		for dock: String in depots:
			mount_depot(dock)

func mount_depot(dock: String) -> void:
	var parent: UI.Element = $Stage.page_root().find(dock)
	var panel := parent.mount("depot")
	panels[dock] = panel
	var data: Dictionary = depots[dock]
	(panel.find("title") as UI.Text).text = data.name
	show_stock(panel, data)
	var quantity := panel.find("quantity") as UI.NumberField
	quantity.value = data.quantity
	quantity.value_changed.connect(func(value: float): data.quantity = value)
	(panel.find("issue") as UI.ActionButton).clicked.connect(issue.bind(panel, data))
	(panel.find("replace") as UI.ActionButton).clicked.connect(change_watch.bind(dock))
	panel.find("pane").scrolled.connect(func(position: Vector2, _delta: Vector2):
		(panel.find("scroll") as UI.Text).text = "Scroll %d" % roundi(position.y))
	var list := panel.find("orders") as UI.ListView
	list.bind_item.connect(bind_order.bind(panel, data))
	list.set_item_count(data.orders.size())

func show_stock(panel: UI.Element, data: Dictionary) -> void:
	(panel.find("stock") as UI.Text).text = "%d in store" % data.stock

func issue(panel: UI.Element, data: Dictionary) -> void:
	if is_finite(data.quantity) and data.quantity >= 1 and data.quantity <= data.stock:
		data.stock -= int(data.quantity)
		show_stock(panel, data)

func bind_order(row: UI.ListItem, index: int, panel: UI.Element, data: Dictionary) -> void:
	(row.find("label") as UI.Text).text = data.orders[index]
	var pick := select_order.bind(row, panel, data)
	if not row.clicked.is_connected(pick):
		row.clicked.connect(pick)

func select_order(row: UI.ListItem, panel: UI.Element, data: Dictionary) -> void:
	if row.index >= 0:
		(panel.find("selection") as UI.Text).text = data.orders[row.index]

func change_watch(dock: String) -> void:
	panels[dock].unmount()
	mount_depot(dock)
