class_name Stepper
extends Button

## [−] [slider] [value] [+]. With a parse callable the value is also a text field that takes any number from lo
## up to cap, past the slider's hi; the slider then sits at its end.

signal value_changed(v: float)

const CELL := 32.0
const FIELD_W := 96.0
const SLIDER_W := 132.0

var value := 0.0
var lo := 0.0
var hi := 1.0
var cap := INF
var step := 1.0
var ladder: Array = []
var fmt: Callable = func(v: float) -> String: return "%.0f" % v
var parse: Callable
var slider_w := SLIDER_W
var _field: LineEdit
var _held_dir := 0
var _held_for := 0.0
var _repeat_at := 0.0
var _hover := 0
var _dragging := false


func _init() -> void:
	focus_mode = Control.FOCUS_ALL
	custom_minimum_size = Vector2(CELL * 2 + 108, 30)
	size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
	for st in ["normal", "hover", "pressed", "hover_pressed", "disabled", "focus"]:
		add_theme_stylebox_override(st, StyleBoxEmpty.new())
	mouse_exited.connect(func() -> void:
		_hover = 0
		queue_redraw())
	resized.connect(_place_field)


func _ready() -> void:
	if not parse.is_valid():
		return
	custom_minimum_size.x = maxf(custom_minimum_size.x, CELL * 2 + slider_w + FIELD_W)
	_field = LineEdit.new()
	_field.alignment = HORIZONTAL_ALIGNMENT_CENTER
	_field.add_theme_font_override("font", Style.font(Style.MONO, 600))
	_field.add_theme_font_size_override("font_size", 14)
	_field.add_theme_color_override("font_color", Style.INK)
	_field.add_theme_color_override("caret_color", Style.INK)
	_field.add_theme_color_override("selection_color", Color(Style.YELLOW, 0.7))
	_field.add_theme_stylebox_override("normal", StyleBoxEmpty.new())
	_field.add_theme_stylebox_override("focus", Style.box(Style.ON_INK, Style.INK, 2, Vector2(4, 0)))
	_field.add_theme_stylebox_override("read_only", StyleBoxEmpty.new())
	_field.select_all_on_focus = true
	_field.editable = not disabled
	_field.text_submitted.connect(func(_t: String) -> void:
		_commit()
		_field.release_focus())
	_field.focus_exited.connect(_commit)
	_field.gui_input.connect(_field_input)
	add_child(_field)
	_place_field()
	_show()


func _place_field() -> void:
	if _field:
		_field.position = Vector2(size.x - CELL - FIELD_W, 0)
		_field.size = Vector2(FIELD_W, size.y)


func _slider_rect() -> Rect2:
	var end := size.x - CELL - (FIELD_W if _field else 0.0)
	return Rect2(CELL, 0, end - CELL, size.y) if _field else Rect2()


func _show() -> void:
	if _field and not _field.has_focus():
		_field.text = str(fmt.call(value))


func _field_input(e: InputEvent) -> void:
	if e is InputEventKey and e.pressed and (e as InputEventKey).keycode == KEY_ESCAPE:
		_show()
		_field.release_focus()
		_field.accept_event()


func _commit() -> void:
	if _field.text.strip_edges() == str(fmt.call(value)):
		return
	var v: float = parse.call(_field.text.strip_edges())
	if not is_nan(v) and v >= lo:
		_apply(minf(v, cap))
	if not _field.has_focus():
		_show()


func _apply(v: float) -> void:
	if v == value:
		_show()
		return
	value = v
	_show()
	queue_redraw()
	value_changed.emit(value)


func set_value_no_signal(v: float) -> void:
	value = v
	_show()
	queue_redraw()


func _ladder_index() -> int:
	var i := 0
	for j in ladder.size():
		if ladder[j] <= value + 1e-6:
			i = j
	return i


func nudge(d: int) -> void:
	if disabled:
		return
	if ladder.size() > 0:
		_apply(ladder[clampi(_ladder_index() + d, 0, ladder.size() - 1)])
	else:
		_apply(clampf(snappedf(value + d * step, step), lo, maxf(hi, value)))


func _from_slider(x: float) -> void:
	var r := _slider_rect()
	var t := clampf((x - r.position.x - 6.0) / maxf(1.0, r.size.x - 12.0), 0.0, 1.0)
	if ladder.size() > 0:
		_apply(ladder[roundi(t * (ladder.size() - 1))])
	else:
		_apply(clampf(snappedf(lerpf(lo, hi, t), step), lo, hi))


func _slider_t() -> float:
	if ladder.size() > 1:
		return _ladder_index() / float(ladder.size() - 1)
	return clampf((value - lo) / maxf(1e-9, hi - lo), 0.0, 1.0)


func _zone(x: float) -> int:
	if x < CELL:
		return -1
	if x >= size.x - CELL:
		return 1
	if _field and _slider_rect().has_point(Vector2(x, 1)):
		return 2
	return -1 if x < size.x / 2.0 and not _field else (1 if not _field else 0)


func _gui_input(e: InputEvent) -> void:
	if e is InputEventMouseMotion:
		var s := _zone(e.position.x)
		if s != _hover:
			_hover = s
			queue_redraw()
		if _dragging and not disabled:
			_from_slider(e.position.x)
		return
	if e is InputEventMouseButton and e.button_index == MOUSE_BUTTON_LEFT:
		if not e.pressed:
			_dragging = false
			return
		var z := _zone(e.position.x)
		if z == 2 and not disabled:
			_dragging = true
			grab_focus()
			_from_slider(e.position.x)
		elif z != 0:
			nudge(z)
		accept_event()
		return
	var d := 0
	if e.is_action_pressed("ui_left"):
		d = -1
	elif e.is_action_pressed("ui_right"):
		d = 1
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
	if _field:
		var s := _slider_rect()
		draw_rect(Rect2(s.end.x - 1, 0, 1, size.y), Style.HAIR)
		var y := size.y / 2.0
		var x0 := s.position.x + 6.0
		var w := s.size.x - 12.0
		var x := x0 + w * _slider_t()
		draw_rect(Rect2(x0, y - 1, w, 2), Color(Style.HAIR, a))
		draw_rect(Rect2(x0, y - 1, x - x0, 2), Color(Style.INK, a))
		var knob := Style.YELLOW if (_hover == 2 or _dragging) and not disabled else Style.INK
		draw_rect(Rect2(x - 4, y - 8, 8, 16), Color(knob, a))
		draw_rect(Rect2(x - 4, y - 8, 8, 16), Color(Style.INK, a), false, 1.0)
	else:
		Style.text(self, Vector2(CELL, size.y / 2.0 + Style.baseline(14, Style.MONO, 600)), str(fmt.call(value)), 14,
			Color(Style.INK, a), Style.MONO, 600, 0.0, HORIZONTAL_ALIGNMENT_CENTER, size.x - CELL * 2)
	draw_rect(Rect2(0.5, 0.5, size.x - 1, size.y - 1), Color(Style.INK, a), false, 1.0)
	if has_focus():
		draw_rect(Rect2(-2, -2, size.x + 4, size.y + 4), Style.INK, false, 2.0)


## Reads "750", "750 ms", "1.5pps", "60%", "2.5k", "1M"; NAN when there is no number.
static func number(text: String) -> float:
	var t := text.to_lower().replace(",", "").strip_edges()
	var m := RegEx.create_from_string("^([-+]?[0-9]*\\.?[0-9]+)\\s*(k|m(?!s))?").search(t)
	if m == null:
		return NAN
	var mult := {"k": 1000.0, "m": 1000000.0}.get(m.get_string(2), 1.0) as float
	return float(m.get_string(1)) * mult
