extends Node3D

const UI := preload("res://addons/yio/nodes.gd")

var stage
var page: String
var camera := Camera3D.new()
var anchors: Array[Node3D] = []
var wall: MeshInstance3D
var shifted := false
var distant := false
var marks := 0
var state := "初始"
var previous_reading := ""
const HOME := [Vector3(-1.15, 0, 1), Vector3(0, 0, -1), Vector3(2.3, 0, -3)]
const SHIFT := [Vector3(.35, .12, 0), Vector3(.28, -.14, 0), Vector3(-.50, .18, 0)]

func setup(ui, id: String) -> void:
	stage = ui
	page = id
	camera.position.z = 5
	add_child(camera)
	camera.current = true
	var root = stage.page_root()
	if id == "H02":
		camera.projection = Camera3D.PROJECTION_ORTHOGONAL
		camera.size = 4
		var anchor := Node3D.new()
		add_child(anchor)
		anchors.append(anchor)
		var model := MeshInstance3D.new()
		var box := BoxMesh.new()
		box.size = Vector3(.32, .24, .08)
		model.mesh = box
		var surface := StandardMaterial3D.new()
		surface.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
		surface.albedo_color = Color("#427860")
		model.material_override = surface
		anchor.add_child(model)
		var mount := Node3D.new()
		mount.position.z = .08
		anchor.add_child(mount)
		stage.follow_world(root.find("world-pin"), anchor, camera, Vector2(-6, -26))
		stage.mount_in_world(root.find("world-plate"), mount, .0074)
	else:
		camera.fov = 53.130102
		for i in 3:
			var anchor := Node3D.new()
			add_child(anchor)
			anchors.append(anchor)
			var suffix: String = ["a", "b", "c"][i]
			stage.follow_world(root.find("pin-" + suffix), anchor, camera, Vector2(-26, -32))
			stage.mount_in_world(root.find("plate-" + suffix), anchor, .008)
		var mesh := BoxMesh.new()
		wall = MeshInstance3D.new()
		mesh.size = Vector3(.44, .40, .06)
		wall.mesh = mesh
		var material := StandardMaterial3D.new()
		material.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
		material.albedo_color = Color("#586478")
		wall.material_override = material
		wall.visible = false
		add_child(wall)
		place()

func place() -> void:
	for i in anchors.size():
		anchors[i].position = HOME[i] + (SHIFT[i] if shifted else Vector3.ZERO)
		stage.page_root().find("fill-" + ["a", "b", "c"][i]).style.width = UI.Length.px(([44, 20, 32] if shifted else [15, 29, 43])[i])
	if distant:
		anchors[0].position.z -= 4
	wall.global_position = camera.project_position(camera.unproject_position(anchors[1].global_position), 2.5)

func action(id: String) -> void:
	if page == "H02":
		if not is_instance_valid(anchors[0]):
			return
		match id:
			"move-camera":
				camera.position.x = .64 if camera.position.x == 0 else 0.
				anchors[0].position = Vector3.ZERO
				state = "相机移动"
			"target-out":
				anchors[0].position = Vector3(20, 0, 0)
				state = "屏外"
			"target-behind":
				anchors[0].position = Vector3(0, 0, 8)
				state = "镜后"
			"target-destroy":
				anchors[0].queue_free()
				state = "销毁"
	else:
		match id:
			"shift-targets": shifted = not shifted
			"shift-view": camera.position.x = .48 if camera.position.x == 0 else 0.
			"change-depth": distant = not distant
			"move-wall": wall.visible = not wall.visible
			"burst":
				for anchor in anchors:
					burst(anchor)
		place()

func burst(anchor: Node3D) -> void:
	var root = stage.page_root()
	var mark = root.get_template("burst-template").instantiate()
	if not root.add_child(mark):
		return
	var follow = stage.follow_world(mark, anchor, camera, Vector2(-6, -48))
	if follow:
		marks += 1
		var spark = mark.find("spark")
		spark.tween(UI.TweenChannel.TRANSLATE).from_values([0, 0]).to_values([0, -28]).duration(.8).start()
		spark.tween(UI.TweenChannel.OPACITY).from_values([1]).to_values([0]).duration(.8).start()
		await get_tree().create_timer(.8).timeout
		if mark.is_live():
			follow.release()
			mark.dispose()
			marks -= 1

func _process(_delta: float) -> void:
	if not stage or is_queued_for_deletion():
		return
	var count: int = stage.resource_counts().world_bindings
	var reading: String
	if page == "H04":
		reading = "临时标记 %d  ·  绑定 %d" % [marks, count]
	elif is_instance_valid(anchors[0]) and camera.is_position_in_frustum(anchors[0].global_position):
		var xy: Vector2 = stage.page_root().find("world-pin").rect.position
		reading = "%s  ·  标记 (%d, %d)  ·  绑定 %d" % [state, roundi(xy.x), roundi(xy.y), count]
	else:
		reading = "%s  ·  标记隐藏  ·  绑定 %d" % [state, count]
	if reading != previous_reading:
		stage.set_text("depth-reading" if page == "H04" else "world-reading", reading)
		previous_reading = reading
