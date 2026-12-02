extends RefCounted

static func to_ancestor(item: CanvasItem, ancestor: CanvasItem = null, snap_transforms := false) -> Transform2D:
	var snap_controls := item.get_viewport().gui_snap_controls_to_pixels
	if ancestor == null and not snap_controls and not snap_transforms:
		return item.get_global_transform()
	var transform := Transform2D.IDENTITY
	while item and item != ancestor:
		var local := item.get_transform()
		# Control can snap its draw origin while retaining the unsnapped layout position.
		if snap_transforms or (snap_controls and item is Control and absf(sin(item.rotation * 4.0)) < 0.00001):
			local.origin = (local.origin + Vector2(0.5, 0.5)).floor()
		transform = local * transform
		if item.top_level:
			break
		item = item.get_parent() as CanvasItem
	return transform
