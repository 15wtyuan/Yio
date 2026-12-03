extends "res://addons/yio/nodes.gd".CustomElement

var ticks := 0
var connections := 0
var disconnections := 0

func attach() -> void:
	if connections:
		return
	connections += 1
	on_update(func(_delta): ticks += 1)
	released.connect(func(): disconnections += 1)
