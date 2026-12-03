extends RefCounted

const UI := preload("res://addons/yio/nodes.gd")
const ICONS := ["amber", "sky", "moss"]
var records := range(10000)
var next_id := 10000
var revisions := {}
var bound := {}
var selected := -1
var taps := 0
var reused := 0
var all_tall := false
var root
var list
var pane
var short_row
var tall_row
var previous_range := ""

func bind(stage) -> void:
	root = stage.page_root()
	list = root.find("spec-list")
	pane = root.find("list-window")
	short_row = root.get_template("short")
	tall_row = root.get_template("tall")
	list.template_selector = choose
	list.item_exit_class = "exiting"
	list.bind_item.connect(bind_row)
	list.item_count = records.size()
	for id in ["jump", "home", "insert", "update", "delete", "move", "batch", "template", "invalid"]:
		root.find("list-" + id).clicked.connect(action.bind(id))
	root.on_update(func(_delta): show_window())

func choose(index: int):
	return tall_row if all_tall or records[index] % 3 == 2 else short_row

func bind_row(row, index: int) -> void:
	var record: int = records[index]
	if not bound.has(row):
		row.on("click", func(_event): pick(row))
		row.released.connect(func(): bound.erase(row), CONNECT_ONE_SHOT)
	elif bound[row] != record:
		reused += 1
	bound[row] = record
	var version: int = revisions.get(record, 1)
	var icon := (record + version - 1) % ICONS.size()
	row.query(UI.YioImage)[0].set_src("reference/%s.png" % ICONS[icon])
	row.query(".wear-fill")[0].style.width = UI.Length.px(8 * (icon + 1))
	row.query(UI.Text)[0].text = "[%d]  记录 %05d  /  v%d" % [index, record, version]
	row.set_class("picked", record == selected)

func pick(row) -> void:
	var old_index := records.find(selected)
	selected = records[row.index]
	taps += 1
	root.find("list-selection").text = "选中 · %05d" % selected
	if old_index >= 0:
		list.refresh_item(old_index)
	list.refresh_item(row.index)
	show_identity()

func show_identity() -> void:
	root.find("list-identity").text = "未选择记录" if selected < 0 else "索引 %d · v%d · 点击 %d" % [
		records.find(selected), revisions.get(selected, 1), taps]

func visible_rows() -> Array:
	var visible := []
	for row in list.query(UI.ListItem):
		if row.index >= 0 and row.rect.end.y > pane.rect.position.y + .1 and row.rect.position.y < pane.rect.end.y - .1:
			visible.append(row)
	visible.sort_custom(func(a, b): return a.index < b.index)
	return visible

func live_instances() -> int:
	return bound.size()

func show_window() -> void:
	var stamp := "%d/%d/%d/%d" % [roundi(pane.scroll_position.y), records.size(), live_instances(), reused]
	if stamp == previous_range:
		return
	previous_range = stamp
	var visible := visible_rows()
	if not visible.is_empty():
		root.find("list-range").text = "可见索引 %d – %d" % [visible.front().index, visible.back().index]
	root.find("list-pool").text = "实例 %d  /  复用 %d" % [live_instances(), reused]
	root.find("list-total").text = "数据 %d" % records.size()

func home() -> void:
	if not records.is_empty():
		list.scroll_to_item(0, false)

func action(id: String) -> void:
	match id:
		"jump": list.scroll_to_item(mini(8000, records.size() - 1), false)
		"home": home()
		"insert":
			home()
			records.push_front(next_id)
			next_id += 1
			list.notify_inserted(0)
			home()
		"update":
			if not records.is_empty():
				home()
				revisions[records[0]] = revisions.get(records[0], 1) + 1
				list.refresh_item(0)
		"delete":
			if not records.is_empty():
				home()
				var removed = records.pop_front()
				revisions.erase(removed)
				if selected == removed:
					selected = -1
					root.find("list-selection").text = "选中 · 无"
				list.notify_removed(0)
		"move":
			if selected >= 0 and records.size() > 1:
				var from := records.find(selected)
				var to := mini(3, records.size() - 1) if from == 0 else 0
				records.remove_at(from)
				records.insert(to, selected)
				list.notify_moved(from, to)
				home()
		"batch":
			for record in records.slice(0, 4):
				revisions[record] = revisions.get(record, 1) + 1
			list.refresh_items()
		"template":
			all_tall = not all_tall
			list.template_selector = choose
			root.find("list-templates").text = "全部高行" if all_tall else "每三项一高行"
		"invalid":
			var previous: Callable = list.template_selector
			list.template_selector = func(index): return null if index == 0 else choose(index)
			root.find("list-templates").text = "已拒绝空模板" if list.template_selector == previous else "空模板被接受"
			list.template_selector = previous
	show_identity()
