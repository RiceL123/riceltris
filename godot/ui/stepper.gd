class_name Stepper
extends Button

## [−] [slider] [value] [+]. With a parse callable the value is also a text field that takes any number from lo
## up to cap, past the slider's hi; the slider then sits at its end.

signal value_changed(v: float)

const SLIDER_W := 132.0
const DARK := Color("1b1e22")
const DARK_HI := Color("2a2e34")
const DARK_LIP := Color("2e3238")

var value := 0.0
var lo := 0.0
var hi := 1.0
var cap := INF
var step := 1.0
var ladder: Array = []
var fmt: Callable = func(v: float) -> String: return "%.0f" % v
var parse: Callable
var slider_w := SLIDER_W
## Drawn as part of the bar under the menu's frame: see dress().
var big := false
var _cell := 32.0
var _field_w := 96.0
var _gap := 0.0
var _pad := 6.0
var _field: LineEdit
var _held_dir := 0
var _held_by: Control
var _held_for := 0.0
var _repeat_at := 0.0
var _hover := 0
var _dragging := false


func _init() -> void:
	focus_mode = Control.FOCUS_ALL
	custom_minimum_size = Vector2(_cell * 2 + 108, 30)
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
	custom_minimum_size.x = maxf(custom_minimum_size.x, _cell * 2 + slider_w + _field_w)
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
	if big:
		_field.add_theme_font_override("font", Style.font(Style.MONO, 700))
		_field.add_theme_font_size_override("font_size", 24 if _cell > 60.0 else 18)
		_field.add_theme_color_override("font_color", Color.WHITE)
		_field.add_theme_color_override("caret_color", Style.YELLOW)
		_field.add_theme_color_override("font_selected_color", Style.INK)
		_field.add_theme_stylebox_override("focus", StyleBoxEmpty.new())
		_field.focus_entered.connect(queue_redraw)
		_field.focus_exited.connect(queue_redraw)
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
		_field.position = Vector2(size.x - _cell - _gap - _field_w, 0)
		_field.size = Vector2(_field_w, size.y - (Style.LIP if big else 0.0))


func _slider_rect() -> Rect2:
	var start := _cell + _gap
	return Rect2(start, 0, size.x - _cell - _field_w - _gap * 2.0 - start, size.y) if _field else Rect2()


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
	var t := clampf((x - r.position.x - _pad) / maxf(1.0, r.size.x - _pad * 2.0), 0.0, 1.0)
	if ladder.size() > 0:
		_apply(ladder[roundi(t * (ladder.size() - 1))])
	else:
		_apply(clampf(snappedf(lerpf(lo, hi, t), step), lo, hi))


func _slider_t() -> float:
	if ladder.size() > 1:
		return _ladder_index() / float(ladder.size() - 1)
	return clampf((value - lo) / maxf(1e-9, hi - lo), 0.0, 1.0)


func _zone(x: float) -> int:
	if x < _cell:
		return -1
	if x >= size.x - _cell:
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
		hold(d, self)
		accept_event()


## A step of `d`, then more for as long as the arrow is held with `by` in focus.
func hold(d: int, by: Control) -> void:
	nudge(d)
	_held_by = by
	_held_dir = d
	_held_for = 0.0
	_repeat_at = 0.35


## Types a value into the field, starting with `digit` if there is one.
func edit(digit := "") -> void:
	if not _field:
		return
	_field.grab_focus()
	_field.edit()
	if digit != "":
		_field.text = digit
		_field.caret_column = digit.length()


func is_typing() -> bool:
	return _field != null and _field.has_focus()


## Takes the look of the bar under the menu's frame. Call it before this enters the tree.
func dress(cell: float, field_w: float) -> void:
	big = true
	_cell = cell
	_field_w = field_w
	_gap = 6.0
	_pad = 22.0
	slider_w = 40.0


func _process(delta: float) -> void:
	if _held_dir == 0:
		return
	if not is_instance_valid(_held_by) or not _held_by.has_focus() or not Input.is_action_pressed("ui_left" if _held_dir < 0 else "ui_right"):
		_held_dir = 0
		return
	_held_for += delta
	while _held_for >= _repeat_at:
		for _i in (5 if _held_for > 1.0 and ladder.is_empty() else 1):
			nudge(_held_dir)
		_repeat_at += 0.06


func _draw_big() -> void:
	if _field:
		var ink := Color.BLACK if Style.light else Color.WHITE
		if _field.get_theme_color("font_color") != ink:
			_field.add_theme_color_override("font_color", ink)
			_field.add_theme_color_override("caret_color", Style.INK if Style.light else Style.YELLOW)
	if Style.light:
		var field := Rect2(_field.position, Vector2(_field_w, size.y)) if _field else Rect2()
		preload("res://ui/light.gd").stepper(self, _cell, _slider_rect() if _field else Rect2(), field, _slider_t(), _pad,
			_hover, has_focus() or _hover == 2 or _dragging, is_typing())
		return
	var edge := size.y - Style.LIP
	var mid := edge / 2.0
	for i in 2:
		var r := Rect2(0.0 if i == 0 else size.x - _cell, 0, _cell, size.y)
		var left := Style.CUT if i == 0 else 0.0
		Style.slab(self, r, left, Style.CUT - left, Style.YELLOW_HI if _hover == (-1 if i == 0 else 1) else Style.YELLOW, Style.YELLOW_LIP)
		Style.text(self, Vector2(r.position.x + (7.0 if i == 0 else -7.0), mid + Style.baseline(34, Style.DISPLAY, 700)), "−" if i == 0 else "+", 34,
			Style.INK, Style.DISPLAY, 700, 0.0, HORIZONTAL_ALIGNMENT_CENTER, _cell)
	if not _field:
		return
	var s := _slider_rect()
	var lit := has_focus() or _hover == 2 or _dragging
	draw_rect(Rect2(s.position, Vector2(s.size.x, edge)), DARK_HI if lit else DARK)
	draw_rect(Rect2(s.position.x, edge, s.size.x, Style.LIP), DARK_LIP)
	var x0 := s.position.x + _pad
	var w := s.size.x - _pad * 2.0
	var x := x0 + w * _slider_t()
	draw_rect(Rect2(x0, mid - 3, w, 6), Color("4a4e56"))
	draw_rect(Rect2(x0, mid - 3, x - x0, 6), Style.YELLOW)
	draw_rect(Rect2(x - 8, mid - 17, 16, 34), Style.YELLOW)
	var typing := is_typing()
	draw_rect(Rect2(_field.position.x, 0, _field_w, edge), DARK_HI if typing else DARK)
	draw_rect(Rect2(_field.position.x, edge, _field_w, Style.LIP), Style.YELLOW if typing else DARK_LIP)


func _draw() -> void:
	if big:
		_draw_big()
		return
	var r := Rect2(Vector2.ZERO, size)
	var a := 0.4 if disabled else 1.0
	draw_rect(r, Style.PAPER_3)
	var cells := [Rect2(0, 0, _cell, size.y), Rect2(size.x - _cell, 0, _cell, size.y)]
	var mid := size.y / 2.0 + Style.baseline(16, Style.MONO, 600)
	for i in 2:
		var on := not disabled and _hover == (-1 if i == 0 else 1)
		var c: Rect2 = cells[i]
		if on:
			draw_rect(c, Style.INK)
		Style.text(self, Vector2(c.position.x, mid), "−" if i == 0 else "+", 16, Color(Style.YELLOW if on else Style.INK, a),
			Style.MONO, 600, 0.0, HORIZONTAL_ALIGNMENT_CENTER, _cell)
	draw_rect(Rect2(_cell, 0, 1, size.y), Style.HAIR)
	draw_rect(Rect2(size.x - _cell - 1, 0, 1, size.y), Style.HAIR)
	if _field:
		var s := _slider_rect()
		draw_rect(Rect2(s.end.x - 1, 0, 1, size.y), Style.HAIR)
		var y := size.y / 2.0
		var x0 := s.position.x + _pad
		var w := s.size.x - _pad * 2.0
		var x := x0 + w * _slider_t()
		draw_rect(Rect2(x0, y - 1, w, 2), Color(Style.HAIR, a))
		draw_rect(Rect2(x0, y - 1, x - x0, 2), Color(Style.INK, a))
		var knob := Style.YELLOW if (_hover == 2 or _dragging) and not disabled else Style.INK
		draw_rect(Rect2(x - 4, y - 8, 8, 16), Color(knob, a))
		draw_rect(Rect2(x - 4, y - 8, 8, 16), Color(Style.INK, a), false, 1.0)
	else:
		Style.text(self, Vector2(_cell, size.y / 2.0 + Style.baseline(14, Style.MONO, 600)), str(fmt.call(value)), 14,
			Color(Style.INK, a), Style.MONO, 600, 0.0, HORIZONTAL_ALIGNMENT_CENTER, size.x - _cell * 2)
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


## A parser that also takes one of `words`, for `word_value`.
static func word_or_number(words: Array, word_value: float) -> Callable:
	return func(text: String) -> float:
		return word_value if text.to_lower().strip_edges() in words else number(text)
