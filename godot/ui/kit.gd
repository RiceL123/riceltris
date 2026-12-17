class_name Kit

const PRIMARY := "primary"


static func _btn_box(bg: Color, border: Color, pad: Vector2, notch := 0) -> StyleBoxFlat:
	var s := Style.box(bg, border, 1 if border.a > 0 else 0, pad)
	s.content_margin_top = pad.y + 1
	if notch > 0:
		s.corner_radius_bottom_right = notch
		s.corner_detail = 1
		s.content_margin_right = pad.x + 6
	return s


static func btn(text: String, on_press: Callable, kind := "", small := false) -> Button:
	var b := Button.new()
	var size := 13 if small else 15
	var pad := Vector2(10, 4) if small else Vector2(18, 8)
	b.text = text.to_upper() + ("  →" if kind == PRIMARY else "")
	b.add_theme_font_override("font", Style.font(Style.DISPLAY, 600, Style.em(size, 0.1)))
	b.add_theme_font_size_override("font_size", size)
	b.size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
	b.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	var clear := Color(0, 0, 0, 0)
	var normal_bg := clear
	var normal_border := Style.INK
	var hover_fg := Style.PAPER_3
	var notch := 0
	if kind == PRIMARY:
		normal_bg = Style.YELLOW
		normal_border = clear
		hover_fg = Style.YELLOW
		notch = 9
	b.add_theme_stylebox_override("normal", _btn_box(normal_bg, normal_border, pad, notch))
	for st in ["hover", "pressed", "hover_pressed"]:
		b.add_theme_stylebox_override(st, _btn_box(Style.INK, Style.INK if normal_border.a > 0 else clear, pad, notch))
	b.add_theme_stylebox_override("disabled", _btn_box(Color(normal_bg, normal_bg.a * 0.4), Color(normal_border, normal_border.a * 0.4), pad, notch))
	b.add_theme_color_override("font_color", Style.INK)
	b.add_theme_color_override("font_focus_color", Style.INK)
	b.add_theme_color_override("font_disabled_color", Color(Style.INK, 0.4))
	for c in ["font_hover_color", "font_pressed_color", "font_hover_pressed_color"]:
		b.add_theme_color_override(c, hover_fg)
	b.pressed.connect(on_press)
	return b


static func seg(labels: Array, selected: int, on_pick: Callable) -> Control:
	var wrap := PanelContainer.new()
	wrap.add_theme_stylebox_override("panel", Style.box(Style.PAPER_3, Style.INK, 1, Vector2(1, 1)))
	wrap.size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
	wrap.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 0)
	wrap.add_child(row)
	var group := ButtonGroup.new()
	for i in labels.size():
		var b := Button.new()
		b.text = str(labels[i]).to_upper()
		b.toggle_mode = true
		b.button_group = group
		b.button_pressed = i == selected
		b.add_theme_font_override("font", Style.font(Style.DISPLAY, 600, Style.em(14, 0.08)))
		b.add_theme_font_size_override("font_size", 14)
		var last := i == labels.size() - 1
		for st in ["normal", "hover", "pressed", "hover_pressed"]:
			var bg := Style.PAPER_3
			if st == "hover":
				bg = Style.PAPER
			elif st != "normal":
				bg = Style.INK
			var s := Style.box(bg, Style.HAIR, 0, Vector2(13, 5))
			s.content_margin_top = 6
			s.border_width_right = 0 if last else 1
			b.add_theme_stylebox_override(st, s)
		b.add_theme_stylebox_override("focus", Style.outline(Style.INK, 2, 1.0))
		b.add_theme_color_override("font_color", Style.INK)
		b.add_theme_color_override("font_hover_color", Style.INK)
		b.add_theme_color_override("font_focus_color", Style.INK)
		b.add_theme_color_override("font_pressed_color", Style.YELLOW)
		b.add_theme_color_override("font_hover_pressed_color", Style.YELLOW)
		b.pressed.connect(func() -> void: on_pick.call(i))
		row.add_child(b)
	return wrap


static func row(text: String, control: Control, hint := "") -> Control:
	if control is Stepper:
		(control as Stepper).slider_w = 60.0
	var m := MarginContainer.new()
	m.set_meta("row", true)
	m.add_theme_constant_override("margin_top", 9)
	m.add_theme_constant_override("margin_bottom", 9)
	m.draw.connect(func() -> void:
		var next := m.get_index() + 1
		var parent := m.get_parent()
		if next < parent.get_child_count() and parent.get_child(next).has_meta("row"):
			m.draw_dashed_line(Vector2(0, m.size.y - 0.5), Vector2(m.size.x, m.size.y - 0.5), Style.HAIR, 1.0, 3.0))
	var line := HBoxContainer.new()
	line.add_theme_constant_override("separation", 18)
	var l := Style.caps(text, 15, Style.INK, 600, 0.08)
	l.custom_minimum_size.x = 80
	l.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	line.add_child(l)
	control.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	line.add_child(control)
	var stack := VBoxContainer.new()
	stack.add_theme_constant_override("separation", 4)
	stack.add_child(line)
	if hint != "":
		stack.add_child(muted(hint))
	m.add_child(stack)
	return m


static func bar(children: Array, top := 16) -> Control:
	var m := MarginContainer.new()
	m.add_theme_constant_override("margin_top", top)
	var f := HFlowContainer.new()
	f.add_theme_constant_override("h_separation", 10)
	f.add_theme_constant_override("v_separation", 10)
	for c in children:
		f.add_child(c)
	m.add_child(f)
	return m


static func keycap(text: String) -> Control:
	var p := PanelContainer.new()
	var s := Style.box(Style.PAPER_3, Style.INK, 1, Vector2(6, 2))
	s.border_width_bottom = 3
	p.add_theme_stylebox_override("panel", s)
	p.custom_minimum_size = Vector2(26, 0)
	p.mouse_filter = Control.MOUSE_FILTER_IGNORE
	var l := Style.label(text, 12, Style.INK, Style.MONO, 600)
	l.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	p.add_child(l)
	return p


static func muted(text: String, size := 13) -> Label:
	var l := Style.label(text, size, Style.MUTE)
	l.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	return l


static func gap(h: float) -> Control:
	var c := Control.new()
	c.custom_minimum_size.y = h
	return c
