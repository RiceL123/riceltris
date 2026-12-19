extends Control
## The bar under the menu's frame, which works the selected item. What a control can be is in scenes.gd.

const GAP := 6.0
const Light := preload("res://ui/light.gd")

var app: Node
## In narrow windows everything on the bar is smaller.
var small := false
## Whether the mouse counts: not after a key has moved the focus, until it moves again.
var pointed := true:
	set(on):
		pointed = on
		for b in _buttons:
			b.queue_redraw()
## What there is to focus, from left to right.
var stops: Array[Control] = []
var _key := ""
var _control := {}
## What each button in use says and does: {label, key, icon, tone, arrow, run}.
var _faces: Array[Dictionary] = []
var _buttons: Array[Button] = []
var _stepper: Stepper
var _text: LineEdit


func _init(owner_app: Node) -> void:
	app = owner_app
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	resized.connect(_place)


## Shows `control`, with `enter` the act that Enter does, or -1. While `key` stays the same its parts stay too, so that
## one being dragged or typed in is not replaced.
func put(key: String, control: Dictionary, enter := -1) -> void:
	if key != _key:
		for c: Control in [_stepper, _text]:
			if c:
				remove_child(c)
				c.queue_free()
		_stepper = null
		_text = null
	_key = key
	_control = control
	_faces = []
	match control.get("type", "none"):
		"acts":
			for i in control.acts.size():
				var act: Dictionary = control.acts[i]
				var tone := "off" if act.get("off", false) else ("quiet" if act.get("quiet", false) else "main")
				_faces.append({"label": act.label, "key": "Enter" if i == enter and not act.get("on", false) else "", "icon": act.get("icon", ""), "tone": tone, "run": act.run})
		"pick":
			_put_pick(control)
		"step":
			_put_stepper(control)
		"text":
			_put_text(control)
	for i in maxi(_faces.size(), _buttons.size()):
		if i == _buttons.size():
			_buttons.append(_new_button(i))
		_buttons[i].visible = i < _faces.size()
		_buttons[i].queue_redraw()
	stops = []
	if _stepper:
		stops.append(_stepper)
	if _text:
		stops.append(_text)
	for i in _faces.size():
		stops.append(_buttons[i])
	_place()


func clear() -> void:
	put("", {})


## Whether a value is being typed here.
func is_typing() -> bool:
	return (_text != null and _text.has_focus()) or (_stepper != null and _stepper.is_typing())


## Starts typing the value, with `digit` as its first one when it was typed elsewhere.
func edit(digit := "") -> void:
	if _stepper:
		_stepper.edit(digit)
	elif _text:
		_text.grab_focus()
		_text.edit()


## One step of the value, and more while the arrow is held with `by` in focus.
func hold(d: int, by: Control) -> void:
	if _stepper:
		_stepper.hold(d, by)


func _put_pick(control: Dictionary) -> void:
	var labels: Array = control.labels
	var now: int = control.current
	var pick: Callable = control.pick
	var need := GAP * (labels.size() - 1)
	for i in labels.size():
		_faces.append({"label": str(labels[i]), "key": "", "icon": "", "tone": "main" if i == now else "quiet", "run": pick.bind(i)})
		need += _need(_faces[i], labels.size())
	if need <= size.x or labels.size() < 2:
		return
	var n := labels.size()
	var shown := str(labels[now]) if now >= 0 else str(control.get("other", "—"))
	_faces = [
		{"label": "", "key": "", "icon": "", "tone": "main", "arrow": -1, "run": pick.bind((maxi(now, 0) + n - 1) % n)},
		{"label": shown, "key": "", "icon": "", "tone": "quiet", "run": pick.bind((now + 1) % n)},
		{"label": "", "key": "", "icon": "", "tone": "main", "arrow": 1, "run": pick.bind((now + 1) % n)},
	]


func _put_stepper(control: Dictionary) -> void:
	if _stepper:
		_stepper.set_value_no_signal(control.value)
		return
	_stepper = Stepper.new()
	_stepper.dress(56.0 if small else 96.0, 96.0 if small else 150.0)
	_stepper.lo = control.lo
	_stepper.hi = control.hi
	_stepper.cap = control.cap
	_stepper.step = control.step
	_stepper.ladder = control.ladder
	_stepper.fmt = control.fmt
	_stepper.parse = control.parse
	_stepper.set_value_no_signal(control.value)
	_stepper.value_changed.connect(func(v: float) -> void: (_control.change as Callable).call(v))
	add_child(_stepper)


func _put_text(control: Dictionary) -> void:
	if control.has("act"):
		var act: Dictionary = control.act
		_faces.append({"label": act.label, "key": "", "icon": "", "tone": "main", "run": func() -> void: (act.run as Callable).call(_text.text)})
	if _text:
		if not _text.has_focus() and _text.text != str(control.value):
			_text.text = control.value
		return
	_text = LineEdit.new()
	_text.text = control.value
	_text.placeholder_text = control.placeholder
	_text.max_length = control.get("max", 0)
	var plain := StyleBoxEmpty.new()
	plain.content_margin_left = 20.0 if small else 44.0
	plain.content_margin_right = 16.0
	for st in ["normal", "focus", "read_only"]:
		_text.add_theme_stylebox_override(st, plain)
	_text.add_theme_font_override("font", Style.font(Style.MONO, 600))
	_text.add_theme_font_size_override("font_size", 15 if small else 20)
	_text.add_theme_color_override("font_color", Color.WHITE)
	_text.add_theme_color_override("font_placeholder_color", Color("7e818a"))
	_text.add_theme_color_override("caret_color", Style.YELLOW)
	_text.text_changed.connect(func(t: String) -> void: (_control.write as Callable).call(t))
	_text.text_submitted.connect(func(t: String) -> void:
		if _control.has("act"):
			(_control.act.run as Callable).call(t)
		else:
			_text.release_focus())
	_text.gui_input.connect(_text_input)
	for sig: Signal in [_text.focus_entered, _text.focus_exited, _text.mouse_entered, _text.mouse_exited]:
		sig.connect(queue_redraw)
	add_child(_text)


func _text_input(e: InputEvent) -> void:
	if e.is_action_pressed("ui_cancel") and not e is InputEventMouse:
		_text.accept_event()
		_text.release_focus()


func _new_button(i: int) -> Button:
	var b := Button.new()
	for st in ["normal", "hover", "pressed", "hover_pressed", "disabled", "focus"]:
		b.add_theme_stylebox_override(st, StyleBoxEmpty.new())
	b.mouse_default_cursor_shape = Control.CURSOR_POINTING_HAND
	b.draw.connect(func() -> void: _draw_button(b, i))
	b.pressed.connect(func() -> void:
		var face := _faces[i]
		if face.tone != "off":
			(face.run as Callable).call())
	add_child(b)
	return b


func _font_size(count: int) -> int:
	return (18 if count <= 2 else 15) if small else (26 if count <= 2 else 20)


func _pad() -> float:
	return 16.0 if small else 26.0


## The width a button of `count` needs to show all it says.
func _need(face: Dictionary, count: int) -> float:
	if face.has("arrow"):
		return 56.0 if small else 96.0
	var w := _pad() * 2.0 + Style.text_width(str(face.label).to_upper(), _font_size(count), Style.DISPLAY, 700, 0.1)
	if face.icon != "":
		w += 36.0 if small else 48.0
	if face.key != "" and not small:
		w += Style.text_width(str(face.key).to_upper(), 11, Style.MONO, 600) + 26.0
	return w


func _place() -> void:
	var w := size.x
	if _stepper:
		_stepper.position = Vector2.ZERO
		_stepper.size = size
	var from := 0.0
	if _text:
		if not _faces.is_empty():
			w = maxf(_need(_faces[0], 1), 120.0 if small else 170.0)
			from = size.x - w
		_text.position = Vector2.ZERO
		_text.size = Vector2(from - GAP if from > 0.0 else size.x, size.y - Style.LIP)
	var n := _faces.size()
	if n > 0:
		var needs: Array[float] = []
		var total := 0.0
		for face in _faces:
			needs.append(_need(face, n))
			total += needs[-1]
		var room := w - GAP * (n - 1)
		var x := from
		for i in n:
			var bw := needs[i] + (room - total) / n if total <= room else needs[i] * room / total
			_buttons[i].position = Vector2(x, 0)
			_buttons[i].size = Vector2(bw, size.y)
			x += bw + GAP
	queue_redraw()


func _draw() -> void:
	if Style.light:
		_draw_light()
		return
	_dress_text(Color.WHITE)
	if _text:
		var r := Rect2(_text.position, Vector2(_text.size.x, size.y))
		var lit := _text.has_focus()
		Style.slab(self, r, 0.0 if small else Style.CUT, 0.0 if small or not _faces.is_empty() else Style.CUT, Stepper.DARK_HI if lit else Stepper.DARK,
			Style.YELLOW if lit else Stepper.DARK_LIP)
	elif _control.get("type", "") == "none":
		Style.slab(self, Rect2(Vector2.ZERO, size), Style.CUT, Style.CUT, Stepper.DARK, Stepper.DARK_LIP)
		var fs := 13 if small else 15
		var lines := Style.wrap(str(_control.text), fs, size.x - 96.0, Style.SANS, 500)
		var y := (size.y - Style.LIP - lines.size() * (fs + 6.0)) / 2.0 + fs
		for line in lines:
			Style.text(self, Vector2(0, y), line, fs, Color("d6d8db"), Style.SANS, 500, 0.0, HORIZONTAL_ALIGNMENT_CENTER, size.x)
			y += fs + 6.0


## The light theme's bar: paper pills, and the text on them black.
func _draw_light() -> void:
	_dress_text(Color.BLACK)
	if _text:
		Light.bar_pill(self, Rect2(_text.position, Vector2(_text.size.x, size.y)), _text.has_focus())
	elif _control.get("type", "") == "none":
		Light.bar_pill(self, Rect2(Vector2.ZERO, size), false)
		var fs := 13 if small else 15
		var lines := Style.wrap(str(_control.text), fs, size.x - 96.0, Style.SANS, 500)
		var y := (size.y - lines.size() * (fs + 6.0)) / 2.0 + fs
		for line in lines:
			Style.text(self, Vector2(0, y), line, fs, Light.GRAPH, Style.SANS, 500, 0.0, HORIZONTAL_ALIGNMENT_CENTER, size.x)
			y += fs + 6.0


func _dress_text(ink: Color) -> void:
	if _text and _text.get_theme_color("font_color") != ink:
		_text.add_theme_color_override("font_color", ink)
		_text.add_theme_color_override("caret_color", Style.INK if Style.light else Style.YELLOW)
		_text.add_theme_color_override("font_placeholder_color", Light.OFF if Style.light else Color("7e818a"))


func _draw_button(b: Button, i: int) -> void:
	if i >= _faces.size():
		return
	var face := _faces[i]
	var n := _faces.size()
	var w := b.size.x
	var hot := b.has_focus() or (b.is_hovered() and pointed)
	var tone: String = face.tone
	if Style.light:
		Light.bar_button(b, str(face.label), "" if small else str(face.key), str(face.icon), int(face.get("arrow", 0)), tone, hot, _font_size(n))
		return
	var bg := Style.YELLOW_HI if hot else Style.YELLOW
	var lip := Style.YELLOW_LIP
	var ink := Style.INK
	if tone == "quiet":
		bg = Color("2e3239") if hot else Color("23272c")
		lip = Color("3a3e45")
		ink = Color("eceef0")
	elif tone == "off":
		bg = Color("1b1e22")
		lip = Color("2a2e34")
		ink = Color("8a8d94")
	var left := Style.CUT if i == 0 and _text == null else 0.0
	var right := Style.CUT if i == n - 1 else 0.0
	Style.slab(b, Rect2(Vector2.ZERO, b.size), left, right, bg, lip)
	var cy := (b.size.y - Style.LIP) / 2.0
	var middle := (w + left / 2.0 - right / 2.0) / 2.0
	if face.has("arrow"):
		var d := 9.0 * float(face.arrow)
		b.draw_colored_polygon(PackedVector2Array([Vector2(middle - d, cy - 12.0), Vector2(middle + d, cy), Vector2(middle - d, cy + 12.0)]), ink)
		return
	var fs := _font_size(n)
	var icon := 0.0
	if face.icon != "":
		icon = 26.0 if small else 34.0
	var key := "" if small else str(face.key).to_upper()
	var kw := Style.text_width(key, 11, Style.MONO, 600) + 12.0 if key != "" else 0.0
	var extra := (icon + 14.0 if icon > 0.0 else 0.0) + (kw + 14.0 if kw > 0.0 else 0.0)
	var label := Style.fit(str(face.label).to_upper(), fs, maxf(10.0, w - extra - 24.0), Style.DISPLAY, 700, 0.1)
	var tw := Style.text_width(label, fs, Style.DISPLAY, 700, 0.1)
	var x := middle - (tw + extra) / 2.0
	if icon > 0.0:
		Icons.line(b, face.icon, Rect2(x, cy - icon / 2.0, icon, icon), ink, 1.4)
		x += icon + 14.0
	Style.text(b, Vector2(x, cy + Style.baseline(fs, Style.DISPLAY, 700)), label, fs, ink, Style.DISPLAY, 700, 0.1)
	if kw > 0.0:
		var kr := Rect2(x + tw + 14.0, cy - 9.0, kw, 18.0)
		b.draw_rect(kr, Style.INK if tone == "main" else Color("3a3e45"))
		Style.text(b, Vector2(kr.position.x, cy + Style.baseline(11, Style.MONO, 600)), key, 11, Style.YELLOW if tone == "main" else Color("d9d8d2"),
			Style.MONO, 600, 0.0, HORIZONTAL_ALIGNMENT_CENTER, kw)
