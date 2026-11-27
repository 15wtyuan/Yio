extends Node

func _ready() -> void:
	await get_tree().process_frame
	print("YIO_GODOT_SMOKE_OK")
	get_tree().quit()
