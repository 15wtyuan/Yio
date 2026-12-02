extends RefCounted

const SIGNALS := [
	&"click", &"down", &"up", &"move", &"roll_over", &"roll_out",
	&"drag_start", &"drag_move", &"drag_end", &"long_press",
	&"key_down", &"key_up", &"focus_in", &"focus_out",
	&"scroll_changed", &"page_changed", &"submitted", &"change_committed",
	&"value_changed", &"checked_changed", &"expanded_changed", &"selection_changed",
	&"transition_end", &"transition_snap", &"tween_complete",
	&"animation_start", &"animation_end", &"animation_iteration", &"animation_key", &"animation_hook",
]

class RoutedEvent extends RefCounted:
	var name: StringName
	var target: RefCounted
	var current_target: RefCounted
	var data: Dictionary
	var _stopped := false
	var _immediate := false

	func _init(signal_name: StringName, hit: RefCounted, payload: Dictionary) -> void:
		name = signal_name
		target = hit
		data = payload

	func stop_propagation() -> void:
		_stopped = true

	func stop_immediate_propagation() -> void:
		_immediate = true
		_stopped = true

class EventSubscription extends RefCounted:
	var _router: WeakRef
	var _handle: int
	var _name: StringName
	var _callback: Callable
	var _capture: bool
	var _once: bool

	func _init(router: RefCounted, handle: int, event_name: StringName, callback: Callable, capture: bool, once: bool) -> void:
		_router = weakref(router)
		_handle = handle
		_name = event_name
		_callback = callback
		_capture = capture
		_once = once

	func dispose() -> void:
		var router: RefCounted = _router.get_ref() if _router else null
		if router:
			router.unsubscribe(self)
		_clear()

	func _clear() -> void:
		_callback = Callable()
		_router = null

var _owner: WeakRef
var _listeners: Dictionary[int, Array] = {}

func _init(api: RefCounted) -> void:
	_owner = weakref(api)

func subscribe(handle: int, event_name: StringName, callback: Callable, capture: bool, once: bool) -> EventSubscription:
	if not SIGNALS.has(event_name) or not callback.is_valid():
		return null
	var subscription := EventSubscription.new(self, handle, event_name, callback, capture, once)
	_listeners.get_or_add(handle, []).append(subscription)
	return subscription

func unsubscribe(subscription: EventSubscription) -> void:
	var hooks: Array = _listeners.get(subscription._handle, [])
	hooks.erase(subscription)
	if hooks.is_empty():
		_listeners.erase(subscription._handle)

func retire(handle: int) -> void:
	for hook: EventSubscription in _listeners.get(handle, []):
		hook._clear()
	_listeners.erase(handle)

func close() -> void:
	for handle in _listeners.keys():
		retire(handle)

func dispatch(event: Dictionary, name: StringName) -> void:
	if _listeners.is_empty() or not SIGNALS.has(name):
		return
	var api: RefCounted = _owner.get_ref()
	if not api or not api._can_dispatch():
		return
	var target: RefCounted = api.wrap_node(event.target)
	if not target or not target.is_live():
		return
	var route: PackedInt64Array = event.get("route", PackedInt64Array())
	if route.is_empty():
		var handle: int = event.target
		while handle >= 0:
			route.append(handle)
			handle = api.runtime.parent_handle(handle)
	var payload := event.duplicate()
	for key in ["route", "row_bindings", "press", "is_click", "target"]:
		payload.erase(key)
	var routed := RoutedEvent.new(name, target, payload)
	for index in range(route.size() - 1, -1, -1):
		_invoke(api, event, route[index], routed, true)
		if routed._stopped:
			if index == 0 and not routed._immediate:
				_invoke(api, event, route[0], routed, false)
			return
	for handle in route:
		_invoke(api, event, handle, routed, false)
		if routed._stopped:
			return

func _invoke(api: RefCounted, raw: Dictionary, handle: int, event: RoutedEvent, capture: bool) -> void:
	if not _listeners.has(handle):
		return
	for subscription: EventSubscription in _listeners[handle].duplicate():
		if not event.target.is_live() or not api._can_dispatch() or not api.bindings_match(raw) or api._click_cancelled(raw):
			return
		if subscription._capture != capture or subscription._name != event.name or not subscription._callback.is_valid():
			continue
		var receiver: RefCounted = api.wrap_node(handle)
		if not receiver or not receiver.is_live():
			return
		event.current_target = receiver
		var callback := subscription._callback
		if subscription._once:
			subscription.dispose()
		callback.call(event)
		if event._immediate:
			return
