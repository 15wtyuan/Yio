extends Node

var items := {
	"compass": ["黄铜罗盘", "在林线以下辨认方向。"],
	"journal": ["野外手记", "记下沿路遇到的植物与地形。"],
	"flint": ["营地火种", "在潮湿的山谷里生起篝火。"],
}
var selected_id := ""

func _ready() -> void:
	for id: String in items:
		$Stage.set_text(id, items[id][0])
	$Stage.activated.connect(select_item)
	select_item("compass")

func select_item(id: String) -> void:
	if not items.has(id):
		return
	if not selected_id.is_empty():
		$Stage.set_class(selected_id, "selected", false)
	selected_id = id
	$Stage.set_class(id, "selected", true)
	$Stage.set_text("detail-name", items[id][0])
	$Stage.set_text("detail-description", items[id][1])
