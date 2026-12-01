class_name Stepper
extends Button

signal value_changed(v: float)

var value := 0.0
var lo := 0.0
var hi := 1.0
var step := 1.0
var ladder: Array = []
var fmt: Callable = func(v: float) -> String: return "%.0f" % v
var _held_dir := 0
var _held_for := 0.0
var _repeat_at := 0.0


func _init() -> void:
	focus_mode = Control.FOCUS_ALL
	alignment = HORIZONTAL_ALIGNMENT_CENTER
	custom_minimum_size.x = 150


func set_value_no_signal(v: float) -> void:
	value = v
	text = "‹   %s   ›" % fmt.call(value)


func nudge(d: int) -> void:
	if disabled:
		return
	var v := value
	if ladder.size() > 0:
		var i := 0
		for j in ladder.size():
			if ladder[j] <= value + 1e-6:
				i = j
		v = ladder[clampi(i + d, 0, ladder.size() - 1)]
	else:
		v = clampf(snappedf(value + d * step, step), lo, hi)
	if v != value:
		set_value_no_signal(v)
		value_changed.emit(value)


func _gui_input(e: InputEvent) -> void:
	var d := 0
	if e.is_action_pressed("ui_left"):
		d = -1
	elif e.is_action_pressed("ui_right"):
		d = 1
	elif e is InputEventMouseButton and e.pressed and e.button_index == MOUSE_BUTTON_LEFT:
		nudge(-1 if e.position.x < size.x / 2 else 1)
		accept_event()
		return
	if d != 0:
		nudge(d)
		_held_dir = d
		_held_for = 0.0
		_repeat_at = 0.35
		accept_event()


func _process(delta: float) -> void:
	if _held_dir == 0:
		return
	if not has_focus() or not Input.is_action_pressed("ui_left" if _held_dir < 0 else "ui_right"):
		_held_dir = 0
		return
	_held_for += delta
	while _held_for >= _repeat_at:
		for _i in (5 if _held_for > 1.0 and ladder.is_empty() else 1):
			nudge(_held_dir)
		_repeat_at += 0.06
