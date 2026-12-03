extends RefCounted

const UI := preload("res://addons/yio/nodes.gd")
const Stage := preload("res://addons/yio/stage.gd")

var stage: Stage
var root: UI.Element
var rules: Array[UI.StyleRegistration] = []
var mask_rule: UI.StyleRegistration
var tall_image := false
var link_clicks := 0
var events: Array[String] = []
var iterations := 0
var completed_tweens := 0
var panel_expanded := false
var playback: UI.AnimationHandle

func _init(museum_stage: Stage, page: String) -> void:
	stage = museum_stage
	root = stage.page_root()
	match page:
		"S01":
			bind_button("read-tree", read_tree)
		"S03":
			bind_button("local-override", func(): root.find("local").classes.toggle("local"))
		"S05":
			bind_button("add-coral", add_rule.bind("#ef896b"))
			bind_button("add-gold", add_rule.bind("#f4bd54"))
			bind_button("undo-rule", undo_rule)
			bind_button("clear-rules", clear_rules)
			bind_button("apply-vars", apply_variables)
			bind_button("remove-vars", remove_variables)
			bind_button("try-invalid", try_invalid_rule)
		"P02":
			bind_button("swap-bitmap", swap_bitmap)
		"P10":
			bind_button("change-masks", change_masks)
		"T01":
			bind_button("measure-type", measure_type)
		"T02":
			bind_button("read-name", read_name)
		"T03":
			for link: UI.Link in root.query(UI.Link):
				link.clicked.connect(read_link.bind(link))
		"A03":
			root.find("iteration-target").animation_iteration.connect(read_iteration)
			bind_button("play-events", play_events)
		"A06":
			bind_button("tween-long", tween_width.bind(192.0))
			bind_button("tween-short", tween_width.bind(96.0))
			bind_button("tween-return", tween_return)
		"A07":
			bind_button("height-tween", tween_height)
		"A09":
			for action: String in ["start", "pause", "seek", "resume", "stop"]:
				bind_button("handle-" + action, control_playback.bind(action))

func bind_button(id: String, callback: Callable) -> void:
	(root.require_node(id, UI.ActionButton) as UI.ActionButton).clicked.connect(callback)

func read_tree() -> void:
	var sample := root.find("sample") as UI.YioContainer
	var ids: Array[String] = []
	for child: UI.Element in sample.children:
		if child.parent == sample and not child.id.is_empty():
			ids.append(child.id)
	stage.set_text("tree-reading", "%s / %s" % [sample.id, " · ".join(ids)])

func add_rule(color: String) -> void:
	var registration := stage.style_sheet.add(".live-plate { --ink:%s }" % color)
	if registration:
		rules.append(registration)
	stage.set_text("rules-reading", "临时规则 %d" % rules.size())

func undo_rule() -> void:
	if not rules.is_empty():
		rules.pop_back().dispose()
	stage.set_text("rules-reading", "临时规则 %d" % rules.size())

func clear_rules() -> void:
	stage.style_sheet.clear()
	rules.clear()
	stage.set_text("rules-reading", "临时规则 0")

func apply_variables() -> void:
	var local := root.find("plate-a").style
	local.set_var("--ink", Color("#b6a6c9"))
	local.set_var("--edge", UI.Length.px(6))
	local.set_var("--alpha", 0.5)
	local.set_var("--cut", "circle(40%)")

func remove_variables() -> void:
	var local := root.find("plate-a").style
	for name: String in ["--ink", "--edge", "--alpha", "--cut"]:
		local.remove_var(name)

func try_invalid_rule() -> void:
	var registration := stage.style_sheet.add(".live-plate[ { color:red }")
	if registration:
		registration.dispose()
		stage.set_text("error-reading", "错误规则被接受")
	elif not stage.style_sheet.last_error.is_empty():
		stage.set_text("error-reading", "已拒绝错误规则")

func swap_bitmap() -> void:
	tall_image = not tall_image
	for image: UI.Element in root.query(".spec-image"):
		image.set_image("reference/tall.png" if tall_image else "reference/wide.png")

func change_masks() -> void:
	var local := root.find("log-variable").style
	if mask_rule:
		mask_rule.dispose()
		mask_rule = null
		local.remove_var("--cut")
	else:
		mask_rule = stage.style_sheet.add(".runtime-mask { clip-path:circle(22px at 32px 40px) }")
		local.set_var("--cut", "polygon(68px 8px,114px 40px,68px 72px)")

func measure_type() -> void:
	var metrics := stage.measure_text("山川", "Museum Sans", 24.0)
	stage.set_text("font-reading", "山川 / %d px / %d 行" % [roundi(metrics.w), metrics.line_count])

func read_name() -> void:
	var chinese := root.find("long-cn") as UI.YioContainer
	var english := root.find("long-en") as UI.YioContainer
	stage.set_text("detail", "%s / %s" % [chinese.text_content, english.text_content])

func read_link(link: UI.Link) -> void:
	link_clicks += 1
	stage.set_text("link-reading", "%d / %s" % [link_clicks, link.href])

func play_events() -> void:
	if playback:
		playback.stop()
	events.clear()
	iterations = 0
	stage.set_text("iteration-reading", "重复 0")
	playback = root.find("event-target").play("markers", 0.8)
	playback.on_start(note_event.bind("开始"))
	playback.on_key(0.25, note_event.bind("25%"))
	playback.on_hook("half", note_event.bind("half"))
	playback.on_end(func():
		note_event("结束")
		playback = null)
	var repeat_target := root.find("iteration-target") as UI.YioContainer
	repeat_target.classes.add("iterating")
	repeat_target.restart_animations()

func note_event(label: String) -> void:
	events.append(label)
	stage.set_text("events-reading", " / ".join(events))

func read_iteration(_name: String, _last_finished: int) -> void:
	iterations += 1
	stage.set_text("iteration-reading", "重复 %d" % iterations)

func tween_width(width: float) -> void:
	var bar := root.find("manual")
	var tween := bar.tween(UI.TweenChannel.WIDTH).from_px(bar.rect.size.x).to_px(width)
	tween.duration(1.0).ease(UI.EaseKind.LINEAR).on_complete(func(node: UI.Element):
		node.style.width = UI.Length.px(width)
		note_completion("tween-reading")).start()

func tween_return() -> void:
	var bar := root.find("manual")
	bar.style.width = UI.Length.px(48)
	var tween := bar.tween(UI.TweenChannel.WIDTH).from_px(48).to_px(192)
	tween.duration(0.8).ease(UI.EaseKind.LINEAR).repeat(1, true)
	tween.on_complete(func(_node: UI.Element): note_completion("tween-reading")).start()

func tween_height() -> void:
	panel_expanded = not panel_expanded
	var height := 48.0 if panel_expanded else 8.0
	var bar := root.find("manual")
	var tween := bar.tween(UI.TweenChannel.HEIGHT).from_px(bar.rect.size.y).to_px(height)
	tween.duration(0.7).ease(UI.EaseKind.LINEAR).on_complete(func(node: UI.Element):
		node.style.height = UI.Length.px(height)
		note_completion("reading")).start()

func note_completion(id: String) -> void:
	completed_tweens += 1
	stage.set_text(id, "完成 %d" % completed_tweens)

func control_playback(action: String) -> void:
	match action:
		"start":
			if playback:
				playback.stop()
			playback = root.find("motor").play("motion", 2.0)
			playback.on_end(func():
				stage.set_text("handle-reading", "结束")
				playback = null)
			stage.set_text("handle-reading", "播放中")
		"pause" when playback != null:
			playback.pause()
			stage.set_text("handle-reading", "暂停")
		"seek" when playback != null:
			playback.pause()
			playback.time = 1.5
			stage.set_text("handle-reading", "75%")
		"resume" when playback != null:
			playback.resume()
			stage.set_text("handle-reading", "播放中")
		"stop":
			if playback:
				playback.stop()
				playback = null
			stage.set_text("handle-reading", "停止")
