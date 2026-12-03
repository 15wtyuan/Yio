extends RefCounted

const Gauge := preload("res://gauge.gd")
var stage
var root
var gauges := []
var extra_row
var guest
var extra_connected := 0
var extra_disconnected := 0
var rule
var last_ticks := 0
var ticks := 0
var subscription
var generation := 0
var completions := 0
var next_frames := 0
var clicks := 0

func bind(host, page: String) -> void:
	stage = host
	root = host.page_root()
	match page:
		"C04": bind_family()
		"C05": bind_list()
		"C06": bind_clock()
		"C07": bind_order()

func button(id: String, callback: Callable) -> void:
	root.find(id).clicked.connect(callback)

func gauge_ticks() -> int:
	var total := 0
	for gauge in gauges:
		total += gauge.ticks
	return total

func read_family() -> void:
	var connections := 0
	var disconnections := 0
	for gauge in gauges:
		connections += gauge.connections
		disconnections += gauge.disconnections
	root.find("lifecycle-reading").text = "连接 %d / 断开 %d" % [connections, disconnections]
	root.find("extra-reading").text = "单件在架 %d / 连接 %d / 断开 %d" % [
		int(guest != null), extra_connected, extra_disconnected]

func remove_guest() -> void:
	if guest:
		if extra_row.is_live():
			extra_row.dispose()
		extra_disconnected += guest.disconnections
		guest = null
		extra_row = null
	read_family()

func bind_family() -> void:
	var family = root.find("family")
	for id in ["primary", "reserve"]:
		var gauge = family.find(id)
		gauge.attach()
		gauges.append(gauge)
	var meter = gauges[0].find("progress")
	var extras = family.find("extra-gauges")
	var blueprint = root.get_template("extra-template")
	button("attach-extra", func():
		if not guest and family.is_live():
			extra_row = blueprint.instantiate()
			extras.add_child(extra_row)
			guest = extra_row.find("guest")
			guest.attach()
			extra_connected += guest.connections
			read_family())
	button("detach-extra", remove_guest)
	button("duplicate", func():
		var accepted: bool = stage.register_component("museum-gauge", Gauge)
		root.find("registration").text = "重复注册被接受" if accepted else "重复注册已拒绝")
	button("read-ticks", func():
		var current := gauge_ticks()
		root.find("tick-reading").text = "组件仍在更新" if current > last_ticks else "组件更新已停止"
		last_ticks = current
		read_family())
	button("part-rule", func():
		if rule:
			rule.dispose()
			rule = null
		else:
			rule = stage.style_sheet.add(".primary::part(strip) { background-color:#f4bd54 }"))
	button("set-meter", func():
		if meter.is_live():
			meter.value = 100 if meter.value == 60 else 60)
	button("remove-family", func():
		family.dispose()
		remove_guest())
	read_family()

func bind_list() -> void:
	var list = root.find("component-list")
	var read := func():
		var stopped := 0
		for gauge in gauges:
			stopped += gauge.disconnections
		root.find("list-life").text = "已绑定 %d / 断开 %d" % [gauges.size(), stopped]
	list.item_template = root.get_template("row-source")
	list.bind_item.connect(func(row, index):
		var gauge = row.find("row-gauge")
		if not gauges.has(gauge):
			gauges.append(gauge)
			gauge.attach()
		gauge.find("row-name").text = "行 %d" % (index + 1)
		read.call())
	list.item_count = 3
	button("dispose-list", func():
		list.dispose()
		read.call())
	button("sample-list", func():
		var current := gauge_ticks()
		root.find("list-sampling").text = "行组件仍在更新" if current > last_ticks else "行组件更新已停止"
		last_ticks = current)

func bind_order() -> void:
	var rack = root.find("rack")
	var a = rack.find("A")
	var read := func():
		var order := PackedStringArray()
		for child in rack.children:
			order.append(child.id)
		root.find("order").text = " · ".join(order)
	a.clicked.connect(func():
		clicks += 1
		root.find("clicks").text = "A 点击 %d" % clicks)
	button("rotate", func():
		rack.set_child_index(rack.child_at(rack.child_count - 1), 0)
		read.call())
	button("swap", func():
		rack.swap_children_at(0, rack.child_count - 1)
		read.call())
	button("park", func():
		if a.parent == rack:
			rack.remove_child(a)
		else:
			rack.insert_child(a, 1)
		read.call())
	read.call()

func start_clock() -> void:
	subscription = root.on_update(func(_dt): ticks += 1)
	root.find("clock-state").text = "逐帧订阅中"

func countdown(version: int, remaining: int) -> void:
	if version != generation:
		return
	if remaining == 0:
		completions += 1
		root.find("countdown").text = "倒数结束 %d 次" % completions
	else:
		root.find("countdown").text = "倒数 %d" % remaining
		stage.call_later(.15, countdown.bind(version, remaining - 1))

func bind_clock() -> void:
	start_clock()
	button("pause-clock", func():
		if subscription:
			subscription.dispose()
			subscription = null
			root.find("clock-state").text = "逐帧订阅已停"
		else:
			start_clock())
	button("read-clock", func():
		root.find("elapsed").text = "累计 %d 帧" % ticks
		root.find("elapsed-change").text = "比上次增加" if ticks > last_ticks else "与上次相同"
		last_ticks = ticks)
	button("start-timer", func():
		generation += 1
		countdown(generation, 3))
	button("queue-frame", func():
		root.find("next-frame").text = "已排入下一帧"
		stage.call_next_frame(func():
			next_frames += 1
			root.find("next-frame").text = "下一帧已执行 %d 次" % next_frames))
	var bar = root.find("bar")
	button("measure-bar", func():
		bar.classes.toggle("wide")
		stage.call_after_layout(func(): root.find("measured").text = "布局完成 %d px" % roundi(bar.rect.size.x)))
