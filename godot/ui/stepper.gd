class_name Stepper
extends Button

signal value_changed(v: float)

const CELL := 32.0

var value := 0.0
var lo := 0.0
var hi := 1.0
var step := 1.0
var ladder: Array = []
var fmt: Callable = func(v: float) -> String: return "%.0f" % v
var _held_dir := 0
var _held_for := 0.0
var _repeat_at := 0.0
var _hover := 0


func _init() -> void:
	focus_mode = Control.FOCUS_ALL
	custom_minimum_size = Vector2(CELL * 2 + 108, 30)
	size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
	for st in ["normal", "hover", "pressed", "hover_pressed", "disabled", "focus"]:
		add_theme_stylebox_override(st, StyleBoxEmpty.new())
	mouse_exited.connect(func() -> void:
		_hover = 0
		queue_redraw())


func set_value_no_signal(v: float) -> void:
	value = v
	queue_redraw()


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


func _side(x: float) -> int:
	return -1 if x < size.x / 2.0 else 1


func _gui_input(e: InputEvent) -> void:
	if e is InputEventMouseMotion:
		var s := _side(e.position.x)
		if s != _hover:
			_hover = s
			queue_redraw()
		return
	var d := 0
	if e.is_action_pressed("ui_left"):
		d = -1
	elif e.is_action_pressed("ui_right"):
		d = 1
	elif e is InputEventMouseButton and e.pressed and e.button_index == MOUSE_BUTTON_LEFT:
		nudge(_side(e.position.x))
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


func _draw() -> void:
	var r := Rect2(Vector2.ZERO, size)
	var a := 0.4 if disabled else 1.0
	draw_rect(r, Style.PAPER_3)
	var cells := [Rect2(0, 0, CELL, size.y), Rect2(size.x - CELL, 0, CELL, size.y)]
	var mid := size.y / 2.0 + Style.baseline(16, Style.MONO, 600)
	for i in 2:
		var on := not disabled and _hover == (-1 if i == 0 else 1)
		var c: Rect2 = cells[i]
		if on:
			draw_rect(c, Style.INK)
		Style.text(self, Vector2(c.position.x, mid), "−" if i == 0 else "+", 16, Color(Style.YELLOW if on else Style.INK, a),
			Style.MONO, 600, 0.0, HORIZONTAL_ALIGNMENT_CENTER, CELL)
	draw_rect(Rect2(CELL, 0, 1, size.y), Style.HAIR)
	draw_rect(Rect2(size.x - CELL - 1, 0, 1, size.y), Style.HAIR)
	draw_rect(Rect2(0.5, 0.5, size.x - 1, size.y - 1), Color(Style.INK, a), false, 1.0)
	Style.text(self, Vector2(CELL, size.y / 2.0 + Style.baseline(14, Style.MONO, 600)), str(fmt.call(value)), 14,
		Color(Style.INK, a), Style.MONO, 600, 0.0, HORIZONTAL_ALIGNMENT_CENTER, size.x - CELL * 2)
	if has_focus():
		draw_rect(Rect2(-2, -2, size.x + 4, size.y + 4), Style.INK, false, 2.0)
