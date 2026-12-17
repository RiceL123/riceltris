extends ScrollContainer
## A page in the menu's frame to read and use, such as the room being hosted: a heading, text, a code to send, a field
## for the one that comes back, and facts. It scrolls when there is more than fits.

## What there is to focus here.
var stops: Array[Control] = []
var _body := VBoxContainer.new()
var _shown: Array = []


func _init() -> void:
	horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	follow_focus = true
	_body.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_body.add_theme_constant_override("separation", 14)
	var m := MarginContainer.new()
	m.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	for side in ["left", "top", "right", "bottom"]:
		m.add_theme_constant_override("margin_" + side, 12)
	m.add_child(_body)
	add_child(m)


## Shows {kicker, title, text, code, facts}, with `copy` and `reply` (a "text" control, see scenes.gd) to work it.
func tell(v: Dictionary) -> void:
	var now := [v.kicker, v.title, v.text, v.code, v.facts, v.get("copied", false), v.has("reply")]
	if now == _shown:
		return
	var at := stops.find(get_viewport().gui_get_focus_owner()) if is_inside_tree() else -1
	_shown = now
	stops = []
	for c in _body.get_children():
		_body.remove_child(c)
		c.queue_free()
	_say(str(v.kicker).to_upper(), 12, Style.YELLOW, Style.MONO, 600, 0.16)
	_say(str(v.title).to_upper(), 34, Color.WHITE, Style.DISPLAY, 700, 0.03)
	if v.text != "":
		_say(v.text, 15, Color("d6d8db"), Style.SANS, 500)
	if v.code != "":
		var box := PanelContainer.new()
		box.add_theme_stylebox_override("panel", Style.box(Color("1b1e22"), Color("3a3e45"), 1, Vector2(14, 12)))
		box.add_child(_line(v.code, 14, Style.YELLOW, Style.MONO, 600, 0.0, TextServer.AUTOWRAP_ARBITRARY))
		_body.add_child(box)
	if v.has("reply"):
		if v.code != "":
			_button("Copied" if v.copied else "Copy code", v.copy)
		_reply(v.reply)
	if not v.facts.is_empty():
		var grid := GridContainer.new()
		grid.columns = 2
		grid.add_theme_constant_override("h_separation", 22)
		grid.add_theme_constant_override("v_separation", 8)
		for f: Array in v.facts:
			grid.add_child(Style.label(str(f[0]).to_upper(), 13, Color("8a8d94"), Style.DISPLAY, 600, 0.14))
			var what := _line(str(f[1]), 13, Color("eceae4"), Style.MONO, 600)
			what.size_flags_horizontal = Control.SIZE_EXPAND_FILL
			grid.add_child(what)
		_body.add_child(grid)
	# What had the focus may be gone: whatever took its place gets it.
	if at >= 0 and not stops.is_empty():
		stops[mini(at, stops.size() - 1)].grab_focus()


## The controls here, or this itself when there are none and some of it is out of sight.
func places() -> Array[Control]:
	if not stops.is_empty():
		return stops
	var out: Array[Control] = []
	var over := _body.get_combined_minimum_size().y + 24.0 > size.y
	focus_mode = Control.FOCUS_ALL if over else Control.FOCUS_NONE
	if over:
		out.append(self)
	return out


## Scrolls by `d`, and tells whether there was anywhere to go.
func scroll_by(d: float) -> bool:
	var from := scroll_vertical
	scroll_vertical = from + int(d)
	return scroll_vertical != from


func _line(text: String, fs: int, color: Color, family: int, weight: int, tracking := 0.0, mode := TextServer.AUTOWRAP_WORD_SMART) -> Label:
	var l := Style.label(text, fs, color, family, weight, tracking)
	l.autowrap_mode = mode
	return l


func _say(text: String, fs: int, color: Color, family: int, weight: int, tracking := 0.0) -> void:
	_body.add_child(_line(text, fs, color, family, weight, tracking))


func _button(label: String, run: Callable) -> void:
	var b := Button.new()
	b.text = label.to_upper()
	b.size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
	b.mouse_default_cursor_shape = Control.CURSOR_POINTING_HAND
	b.add_theme_font_override("font", Style.font(Style.DISPLAY, 700, Style.em(16, 0.1)))
	b.add_theme_font_size_override("font_size", 16)
	for st in ["normal", "hover", "pressed", "hover_pressed", "focus"]:
		var face := Style.YELLOW if st == "normal" else Style.YELLOW_HI
		b.add_theme_stylebox_override(st, Style.outline(Color.WHITE, 2, 0.0) if st == "focus" else Style.box(face, face, 0, Vector2(18, 8)))
	for c in ["font_color", "font_hover_color", "font_pressed_color", "font_hover_pressed_color", "font_focus_color"]:
		b.add_theme_color_override(c, Style.INK)
	b.pressed.connect(run)
	_body.add_child(b)
	stops.append(b)


func _reply(c: Dictionary) -> void:
	var field := LineEdit.new()
	field.text = c.value
	field.placeholder_text = c.placeholder
	field.add_theme_font_override("font", Style.font(Style.MONO, 600))
	field.add_theme_font_size_override("font_size", 15)
	field.add_theme_color_override("font_color", Color.WHITE)
	field.add_theme_color_override("font_placeholder_color", Color("7e818a"))
	field.add_theme_color_override("caret_color", Style.YELLOW)
	field.add_theme_stylebox_override("normal", Style.box(Color("1b1e22"), Color("4a4e56"), 1, Vector2(14, 11)))
	field.add_theme_stylebox_override("focus", Style.box(Color("2a2e34"), Style.YELLOW, 1, Vector2(14, 11)))
	field.text_changed.connect(c.write)
	field.text_submitted.connect(c.act.run)
	_body.add_child(field)
	stops.append(field)
	_button(c.act.label, func() -> void: (c.act.run as Callable).call(field.text))
