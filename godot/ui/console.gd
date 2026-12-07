class_name Console
extends Control

const PLUS := [[0.08, 0.18], [0.22, 0.76], [0.71, 0.12], [0.88, 0.40], [0.93, 0.83], [0.15, 0.48], [0.64, 0.90], [0.47, 0.06], [0.80, 0.64]]
const ARC := [34.0, 10.0, 0.0, 10.0, 34.0]
const CARD := Vector2(290, 76)
const TILE := Vector2(132, 104)
const LIGHT := [Color("e9e9e5"), Color("c8c8c3")]
const LIGHT_HOVER := [Color("f6f6f2"), Color("d6d6d1")]
const LIT := [Color("fffbe0"), Color("ffe100")]
const TILE_LIGHT := [Color("ededea"), Color("c4c4bf")]
const ON_DARK := Color("e9e8e3")
const READOUT := Color("9a9da4")

var app: Node
var pages: Node
var selected := 0
var records := {}
var _sway := Vector2.ZERO
var _sway_tween: Tween
var _disc_d := 400.0
var _disc_c := Vector2.ZERO
var _bg: TextureRect
var _hud: Control
var _cards: Control
var _tiles: Control
var _disc: Disc
var _buttons: Control
var _badge: Control
var _card_nodes: Array[Button] = []
var _tile_nodes: Array[Button] = []
var _start: Button
var _lan: Button
var _resume: Button
var _bag: Control
var _name: LineEdit
var _runs: Label
var _avatar: Control
var _compact := false


func _init(owner_app: Node, owner_pages: Node) -> void:
	app = owner_app
	pages = owner_pages
	selected = app.mode_index()
	set_anchors_preset(Control.PRESET_FULL_RECT)
	mouse_filter = Control.MOUSE_FILTER_PASS
	clip_contents = true


func _ready() -> void:
	records = app.mode_records()
	_bg = TextureRect.new()
	var g := GradientTexture2D.new()
	g.fill = GradientTexture2D.FILL_RADIAL
	g.fill_from = Vector2(0.5, 0.52)
	g.fill_to = Vector2(1.1, 0.52)
	var grad := Gradient.new()
	grad.offsets = PackedFloat32Array([0.0, 0.55, 1.0])
	grad.colors = PackedColorArray([Color("23272c"), Color("15171a"), Color("0c0d0f")])
	g.gradient = grad
	g.width = 256
	g.height = 256
	_bg.texture = g
	_bg.stretch_mode = TextureRect.STRETCH_SCALE
	_bg.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	_bg.set_anchors_preset(Control.PRESET_FULL_RECT)
	_bg.mouse_filter = Control.MOUSE_FILTER_IGNORE
	add_child(_bg)
	var field := Control.new()
	field.set_anchors_preset(Control.PRESET_FULL_RECT)
	field.mouse_filter = Control.MOUSE_FILTER_IGNORE
	field.draw.connect(func() -> void: _draw_field(field))
	add_child(field)
	set_meta("field", field)
	_build_hud()
	_cards = _group()
	_tiles = _group()
	_disc = Disc.new(self)
	add_child(_disc)
	_buttons = _group()
	_build_cards()
	_build_tiles()
	_build_buttons()
	_build_badge()
	resized.connect(_layout)
	_layout()
	_select(selected)
	_enter()


func _group() -> Control:
	var c := Control.new()
	c.mouse_filter = Control.MOUSE_FILTER_IGNORE
	add_child(c)
	return c


func _motion() -> bool:
	return not app.reduced_motion


func _gui_input(e: InputEvent) -> void:
	if e is InputEventMouseMotion and _motion() and not _compact:
		var target: Vector2 = e.position / size - Vector2(0.5, 0.5)
		if _sway_tween:
			_sway_tween.kill()
		_sway_tween = create_tween().set_trans(Tween.TRANS_CUBIC).set_ease(Tween.EASE_OUT)
		_sway_tween.tween_method(_apply_sway, _sway, target, 0.6)


func _apply_sway(v: Vector2) -> void:
	_sway = v
	_place_groups()
	(get_meta("field") as Control).queue_redraw()


func _place_groups() -> void:
	var s := Vector2.ZERO if _compact else _sway
	_cards.position = Vector2(s.x * 10, s.y * 7)
	_tiles.position = Vector2(s.x * 10, s.y * 7)
	_disc.position = _disc_c - Vector2(_disc_d, _disc_d) / 2.0 + Vector2(s.x * 5, s.y * 4)
	_buttons.position = Vector2(s.x * 12, s.y * 9)


func _draw_field(f: Control) -> void:
	var off := Vector2(-14 * _sway.x, -10 * _sway.y)
	if not _compact:
		f.draw_arc(_disc_c + off, _disc_d * 0.78, 0, TAU, 160, Color(1, 1, 1, 0.05), 1.0, true)
		f.draw_arc(_disc_c + off, _disc_d * 1.05, 0, TAU, 200, Color(1, 1, 1, 0.035), 1.0, true)
	for p in PLUS:
		var c := Vector2(p[0], p[1]) * size + off
		f.draw_rect(Rect2(c.x - 7, c.y, 14, 1), Color(1, 1, 1, 0.32))
		f.draw_rect(Rect2(c.x, c.y - 7, 1, 14), Color(1, 1, 1, 0.32))


func _build_hud() -> void:
	_hud = Control.new()
	_hud.mouse_filter = Control.MOUSE_FILTER_IGNORE
	add_child(_hud)
	var version: String = RiceltrisGame.about().version
	_hud.draw.connect(func() -> void:
		Pages.draw_mark(_hud, Vector2(34, 22))
		Style.text(_hud, Vector2(83, 45), "RICELTRIS", 24, ON_DARK, Style.DISPLAY, 700, 0.16)
		var x := 83 + Style.text_width("RICELTRIS", 24, Style.DISPLAY, 700, 0.16) + 12
		Style.text(_hud, Vector2(x, 44), "v" + version, 11, Style.MUTE_ON_INK, Style.MONO, 500, 0.1)
		if _compact:
			return
		var items := ["P2P · NO SERVER", "RUST CORE · GODOT"]
		var rx := size.x - 34 - (_resume.size.x + 28 if _resume.visible else 0.0)
		for i in range(items.size() - 1, -1, -1):
			var w := Style.text_width(items[i], 11, Style.MONO, 500, 0.12)
			rx -= w
			Style.text(_hud, Vector2(rx, 40), items[i], 11, READOUT, Style.MONO, 500, 0.12)
			if i == 0:
				_hud.draw_rect(Rect2(rx - 15, 32, 7, 7), Style.GOOD)
				_hud.draw_rect(Rect2(rx - 17, 30, 11, 11), Color(Style.GOOD, 0.2))
			rx -= 22)
	_resume = Button.new()
	_resume.visible = app.has_game_to_resume()
	_resume.text = ""
	_resume.focus_mode = Control.FOCUS_ALL
	_flat(_resume)
	var label := "RESUME · %s" % app.resume_summary().to_upper() if _resume.visible else ""
	_resume.custom_minimum_size = Vector2(Style.text_width(label, 15, Style.DISPLAY, 700, 0.1) + 56, 34)
	_resume.draw.connect(func() -> void:
		var w := _resume.size.x
		var h := _resume.size.y
		var bg := Style.YELLOW.lightened(0.25) if _resume.is_hovered() else Style.YELLOW
		_resume.draw_colored_polygon(PackedVector2Array([Vector2.ZERO, Vector2(w, 0), Vector2(w - 10, h), Vector2(0, h)]), bg)
		_resume.draw_colored_polygon(PackedVector2Array([Vector2(12, h / 2 - 6), Vector2(21, h / 2), Vector2(12, h / 2 + 6)]), Style.INK)
		Style.text(_resume, Vector2(31, h / 2 + Style.baseline(15, Style.DISPLAY, 700)), label, 15, Style.INK, Style.DISPLAY, 700, 0.1)
		if _resume.has_focus():
			_resume.draw_rect(Rect2(2, 2, w - 14, h - 4), Style.INK, false, 2.0))
	_resume.pressed.connect(func() -> void: app.resume())
	add_child(_resume)


func _flat(b: Button) -> void:
	for st in ["normal", "hover", "pressed", "hover_pressed", "disabled", "focus"]:
		b.add_theme_stylebox_override(st, StyleBoxEmpty.new())


static func gradient_poly(ci: CanvasItem, pts: PackedVector2Array, top: Color, bottom: Color, y0: float, y1: float) -> void:
	if Geometry2D.triangulate_polygon(pts).is_empty():
		return
	var cols := PackedColorArray()
	for p in pts:
		cols.append(top.lerp(bottom, clampf((p.y - y0) / maxf(1.0, y1 - y0), 0.0, 1.0)))
	ci.draw_polygon(pts, cols)


static func shifted(pts: PackedVector2Array, d: Vector2) -> PackedVector2Array:
	var out := PackedVector2Array()
	for p in pts:
		out.append(p + d)
	return out


func _build_cards() -> void:
	for i in app.MODES.size():
		var m: Dictionary = app.MODES[i]
		var b := Button.new()
		_flat(b)
		b.size = CARD
		b.focus_mode = Control.FOCUS_ALL
		b.draw.connect(func() -> void: _draw_card(b, i))
		b.pressed.connect(func() -> void:
			if selected == i:
				app.start_mode(i)
			else:
				_select(i))
		b.focus_entered.connect(func() -> void: _select(i))
		_cards.add_child(b)
		_card_nodes.append(b)
		if m.has("short"):
			b.tooltip_text = m.name
	_bag = HBoxContainer.new()
	_bag.add_theme_constant_override("separation", 10)
	var l := Style.label("BAG", 12, Style.MUTE_ON_INK, Style.MONO, 600, 0.12)
	l.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	_bag.add_child(l)
	_bag.add_child(dark_seg(["7", "14", "Rnd"], int(app.cfg.randomizer), func(i: int) -> void: app.set_setting("randomizer", i)))
	_cards.add_child(_bag)


static func dark_seg(labels: Array, current: int, on_pick: Callable) -> Control:
	var wrap := PanelContainer.new()
	wrap.add_theme_stylebox_override("panel", Style.box(Color(0, 0, 0, 0), Color("4a4d55"), 1, Vector2(1, 1)))
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 0)
	wrap.add_child(row)
	var group := ButtonGroup.new()
	for i in labels.size():
		var b := Button.new()
		b.text = str(labels[i]).to_upper()
		b.toggle_mode = true
		b.button_group = group
		b.button_pressed = i == current
		b.add_theme_font_override("font", Style.font(Style.DISPLAY, 600, Style.em(14, 0.08)))
		b.add_theme_font_size_override("font_size", 14)
		for st in ["normal", "hover", "pressed", "hover_pressed"]:
			var bg := Color(0, 0, 0, 0)
			if st == "hover":
				bg = Color("24262b")
			elif st != "normal":
				bg = Style.YELLOW
			var s := Style.box(bg, Style.LINE, 0, Vector2(12, 3))
			s.content_margin_top = 4
			s.border_width_right = 0 if i == labels.size() - 1 else 1
			b.add_theme_stylebox_override(st, s)
		b.add_theme_stylebox_override("focus", Style.outline(Style.YELLOW, 2, 1.0))
		for c in ["font_color", "font_hover_color", "font_focus_color"]:
			b.add_theme_color_override(c, Color("c9cad0"))
		b.add_theme_color_override("font_pressed_color", Style.INK)
		b.add_theme_color_override("font_hover_pressed_color", Style.INK)
		b.pressed.connect(func() -> void: on_pick.call(i))
		row.add_child(b)
	return wrap


func _draw_card(b: Button, i: int) -> void:
	var m: Dictionary = app.MODES[i]
	var on := selected == i
	var shift := -14.0 if on else (-6.0 if b.is_hovered() else 0.0)
	if _compact:
		shift = 0.0
	var w := b.size.x
	var h := b.size.y
	var slant := 14.0
	var plate := PackedVector2Array([Vector2(slant + shift, 0), Vector2(w + shift, 0), Vector2(w - slant + shift, h), Vector2(shift, h)])
	b.draw_colored_polygon(shifted(plate, Vector2(5, 5)), Color(0, 0, 0, 0.45))
	if not _compact:
		var arc: float = ARC[i]
		var len := size.x * 0.02 + arc - shift
		var stripe := Color(1, 0.88, 0, 0.8) if on else Color(1, 1, 1, 0.25)
		for k in 3:
			b.draw_rect(Rect2(w + shift, h / 2.0 - 4 + k * 4, len, 1), stripe)
	var cols: Array = LIT if on else (LIGHT_HOVER if b.is_hovered() else LIGHT)
	gradient_poly(b, plate, cols[0], cols[1], 0, h)
	b.draw_line(plate[0] + Vector2(1, 0.5), plate[1] + Vector2(0, 0.5), Color(1, 1, 1, 0.9), 1.0)
	if b.has_focus():
		b.draw_polyline(plate + PackedVector2Array([plate[0]]), Style.INK, 2.0)
	var ink := Style.INK if on else Color("1a1c20")
	var icon := 26.0 if _compact else 40.0
	Icons.line(b, m.icon, Rect2(Vector2(shift + 22, (h - icon) / 2.0), Vector2(icon, icon)), ink, 2.4)
	var fs := 20 if _compact else 26
	var label := str(m.get("short", m.name)).to_upper()
	Style.text(b, Vector2(shift + 22 + icon + 18, h / 2.0 + Style.baseline(fs, Style.DISPLAY, 700)), label, fs, ink, Style.DISPLAY, 700, 0.06)
	var label_end := shift + 22 + icon + 18 + Style.text_width(label, fs, Style.DISPLAY, 700, 0.06)
	if label_end + 12 < w + shift - 36:
		Style.text(b, Vector2(w + shift - 36, h / 2.0 + Style.baseline(11, Style.MONO, 600)), str(i + 1), 11,
			Style.INK if on else Style.MUTE, Style.MONO, 600)


const TILES := [["Handling", "settings", "settings:0"], ["Controls", "controls", "settings:1"], ["Skins", "skins", "settings:4"],
	["Sound", "sound", "settings:3"], ["Replays", "replays", "replays"], ["Scoring", "scoring", "scoring"],
	["LAN Room", "lan", "lan"], ["About", "about", "about"]]


func _build_tiles() -> void:
	for i in TILES.size():
		var t: Array = TILES[i]
		var b := Button.new()
		_flat(b)
		b.size = TILE
		b.focus_mode = Control.FOCUS_ALL
		b.draw.connect(func() -> void: _draw_tile(b, t))
		b.pressed.connect(func() -> void: _go(t[2]))
		_tiles.add_child(b)
		_tile_nodes.append(b)


func _go(target: String) -> void:
	if target.begins_with("settings:"):
		pages.settings_tab = int(target.get_slice(":", 1))
		pages.show_page("settings")
	else:
		pages.show_page(target)


func _draw_tile(b: Button, t: Array) -> void:
	var lit := b.is_hovered() or b.has_focus()
	var dy := -4.0 if lit and not _compact else 0.0
	var w := b.size.x
	var h := b.size.y
	var c := 12.0
	var plate := PackedVector2Array([Vector2(0, dy), Vector2(w - c, dy), Vector2(w, c + dy), Vector2(w, h + dy),
		Vector2(c, h + dy), Vector2(0, h - c + dy)])
	b.draw_colored_polygon(shifted(plate, Vector2(5, 5 - dy)), Color(0, 0, 0, 0.45))
	var cols: Array = LIT if lit else TILE_LIGHT
	gradient_poly(b, plate, cols[0], cols[1], dy, h + dy)
	b.draw_line(Vector2(1, dy + 0.5), Vector2(w - c, dy + 0.5), Color(1, 1, 1, 0.9), 1.0)
	var fs := 13 if _compact else 16
	var icon := 32.0 if _compact else 38.0
	var top := (h - icon - 8 - fs) / 2.0 + dy
	Icons.line(b, t[1], Rect2(Vector2((w - icon) / 2.0, top), Vector2(icon, icon)), Color("1a1c20"), 2.4)
	Style.text(b, Vector2(0, top + icon + 8 + fs * 0.8), str(t[0]).to_upper(), fs, Color("1a1c20"), Style.DISPLAY, 700, 0.08,
		HORIZONTAL_ALIGNMENT_CENTER, w)


func _build_buttons() -> void:
	_start = _dbtn("START", "ENTER", true, func() -> void: app.start_mode(selected))
	_lan = _dbtn("LAN ROOM", "L", false, func() -> void: pages.show_page("lan"))


func _dbtn(text: String, key: String, primary: bool, go: Callable) -> Button:
	var b := Button.new()
	_flat(b)
	b.focus_mode = Control.FOCUS_ALL
	b.draw.connect(func() -> void:
		var dy := 0.0 if _compact else (-2.0 if b.is_hovered() else 0.0)
		var w := b.size.x
		var h := b.size.y
		var pts := PackedVector2Array([Vector2(18, dy), Vector2(w - 18, dy), Vector2(w, h + dy), Vector2(0, h + dy)])
		var lift := 0.08 if b.is_hovered() else 0.0
		if primary:
			var k := 0.45
			var mid_l := Vector2(18 * (1.0 - k), dy + h * k)
			var mid_r := Vector2(w - 18 * (1.0 - k), dy + h * k)
			gradient_poly(b, PackedVector2Array([pts[0], pts[1], mid_r, mid_l]), Color("fff27a").lightened(lift), Style.YELLOW.lightened(lift), dy, dy + h * k)
			gradient_poly(b, PackedVector2Array([mid_l, mid_r, pts[2], pts[3]]), Style.YELLOW.lightened(lift), Color("e8c900").lightened(lift), dy + h * k, dy + h)
		else:
			gradient_poly(b, pts, Color("f2f1ec").lightened(lift), Color("cfcfca").lightened(lift), dy, h + dy)
		b.draw_rect(Rect2(4, h + dy - 4, w - 8, 4), Color(0, 0, 0, 0.18))
		if b.has_focus():
			b.draw_polyline(pts + PackedVector2Array([pts[0]]), Style.INK, 2.0)
		var fs := 19 if _compact else 24
		var icon := 26.0 if _compact else 30.0
		var label_w := Style.text_width(text, fs, Style.DISPLAY, 700, 0.1)
		var x := 30.0 if not _compact else (w - icon - 12 - label_w) / 2.0
		var ic: String = app.MODES[selected].icon if primary else "lan"
		Icons.line(b, ic, Rect2(Vector2(x, (h - icon) / 2.0 + dy), Vector2(icon, icon)), Style.INK, 2.6)
		Style.text(b, Vector2(x + icon + 12, h / 2.0 + dy + Style.baseline(fs, Style.DISPLAY, 700)), text, fs, Style.INK, Style.DISPLAY, 700, 0.1)
		if not _compact and x + icon + 12 + label_w + 16 + Style.text_width(key, 10, Style.MONO, 600) <= w - 30:
			Style.text(b, Vector2(0, h / 2.0 + dy + Style.baseline(10, Style.MONO, 600)), key, 10, Color(Style.INK, 0.6), Style.MONO, 600, 0.0,
				HORIZONTAL_ALIGNMENT_RIGHT, w - 30))
	b.pressed.connect(go)
	_buttons.add_child(b)
	return b


func _build_badge() -> void:
	_badge = Control.new()
	_badge.size = Vector2(300, 86)
	_badge.draw.connect(func() -> void:
		var w := _badge.size.x
		var h := _badge.size.y
		var pts := Style.notched(Rect2(Vector2.ZERO, Vector2(w, h)), 16)
		gradient_poly(_badge, pts, Color(0.141, 0.149, 0.169, 0.95), Color(0.086, 0.094, 0.106, 0.95), 0, h)
		_badge.draw_polyline(pts + PackedVector2Array([pts[0]]), Style.INK_LINE, 1.0)
		_badge.draw_rect(Rect2(0, 0, w - 16, 2), Style.TICK))
	add_child(_badge)
	_avatar = Control.new()
	_avatar.position = Vector2(10, 11)
	_avatar.size = Vector2(64, 64)
	_avatar.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_avatar.draw.connect(func() -> void:
		_avatar.draw_rect(Rect2(0, 0, 64, 64), Color("0c0d0f"))
		_avatar.draw_rect(Rect2(0.5, 0.5, 63, 63), Color("4a4d55"), false, 1.0)
		var tint: int = app.MODES[selected].tint
		var cells := RiceltrisGame.piece_cells(tint)
		for k in range(0, cells.size(), 2):
			app.draw_block(_avatar, Rect2(8 + cells[k] * 12, 20 + cells[k + 1] * 12, 12, 12), tint))
	_badge.add_child(_avatar)
	var who := VBoxContainer.new()
	who.position = Vector2(88, 10)
	who.size = Vector2(200, 66)
	who.add_theme_constant_override("separation", 0)
	who.add_child(Style.label("OPERATOR", 10, Style.MUTE_ON_INK, Style.MONO, 500, 0.16))
	_name = LineEdit.new()
	_name.text = app.player_name()
	_name.max_length = 16
	_name.flat = true
	_name.add_theme_font_override("font", Style.font(Style.DISPLAY, 700, Style.em(26, 0.04)))
	_name.add_theme_font_size_override("font_size", 26)
	_name.add_theme_color_override("font_color", Color.WHITE)
	_name.add_theme_color_override("caret_color", Style.YELLOW)
	_name.add_theme_color_override("selection_color", Color(Style.YELLOW, 0.4))
	var plain := StyleBoxEmpty.new()
	_name.add_theme_stylebox_override("normal", plain)
	var under := StyleBoxFlat.new()
	under.bg_color = Color(0, 0, 0, 0)
	under.border_color = Style.YELLOW
	under.border_width_bottom = 2
	_name.add_theme_stylebox_override("focus", under)
	_name.text_submitted.connect(func(_t: String) -> void: _name.release_focus())
	_name.focus_exited.connect(func() -> void:
		var t := _name.text.strip_edges()
		if t != "":
			app.set_setting("name", t)
		_name.text = app.player_name())
	who.add_child(_name)
	var runs := HBoxContainer.new()
	runs.add_theme_constant_override("separation", 6)
	runs.add_child(Style.label("RUNS", 11, READOUT, Style.MONO, 500, 0.1))
	var total := 0
	for k in records:
		total += int(records[k].runs)
	_runs = Style.label(str(total), 11, Style.YELLOW, Style.MONO, 700, 0.1)
	runs.add_child(_runs)
	who.add_child(runs)
	_badge.add_child(who)


func _select(i: int) -> void:
	selected = i
	for b in _card_nodes:
		b.queue_redraw()
	if _start:
		_start.queue_redraw()
	if _avatar:
		_avatar.queue_redraw()
	_disc.set_mode(app.MODES[i], records.get(app.MODES[i].key, {"runs": 0, "last": ""}))


func focus_selected() -> void:
	_card_nodes[selected].grab_focus()


func handle_key(e: InputEventKey) -> bool:
	if _name.has_focus():
		return false
	match e.physical_keycode:
		KEY_ENTER, KEY_KP_ENTER:
			var f := get_viewport().gui_get_focus_owner()
			if f == null or f in _card_nodes:
				app.start_mode(selected)
				return true
		KEY_L:
			pages.show_page("lan")
			return true
		KEY_UP, KEY_DOWN:
			var f := get_viewport().gui_get_focus_owner()
			if f == null or f in _card_nodes:
				var n: int = app.MODES.size()
				_card_nodes[(selected + (1 if e.physical_keycode == KEY_DOWN else n - 1)) % n].grab_focus()
				return true
	var digit := e.physical_keycode - KEY_1
	if digit >= 0 and digit < app.MODES.size():
		app.start_mode(digit)
		return true
	return false


func _layout() -> void:
	var w := size.x
	var h := size.y
	if w <= 0:
		return
	_compact = w < 980
	_hud.size = Vector2(w, 70)
	_resume.position = Vector2(w - 34 - _resume.custom_minimum_size.x, 22)
	_resume.size = _resume.custom_minimum_size
	var card_size := Vector2(0, 58) if _compact else CARD
	var tile_size := Vector2(0, 88) if _compact else TILE
	if _compact:
		_disc_d = minf(w * 0.84, 520)
		_disc_c = Vector2(w / 2.0, 90 + _disc_d / 2.0)
		var y := _disc_c.y + _disc_d / 2.0 + 70
		var cw := minf(170.0, (w - 32 - 4 * 10) / 5.0)
		var x := (w - (cw * 5 + 40)) / 2.0
		for i in _card_nodes.size():
			_card_nodes[i].position = Vector2(x + i * (cw + 10), y)
			_card_nodes[i].size = Vector2(cw, card_size.y)
		_bag.position = Vector2((w - _bag.get_combined_minimum_size().x) / 2.0, y + 72)
		_bag.size = _bag.get_combined_minimum_size()
		var tw := (w - 32 - 3 * 12) / 4.0
		var ty := y + 120
		for i in _tile_nodes.size():
			_tile_nodes[i].position = Vector2(16 + (i % 4) * (tw + 12), ty + int(i / 4) * (tile_size.y + 12))
			_tile_nodes[i].size = Vector2(tw, tile_size.y)
		_badge.position = Vector2(16, maxf(ty + 2 * (tile_size.y + 12) + 10, h - 102))
		_badge.size = Vector2(w - 32, 86)
		custom_minimum_size.y = ty + 2 * (tile_size.y + 12) + 10 + 86 + 16
	else:
		_disc_d = minf(minf(h * 0.68, w * 0.46), 640)
		_disc_c = Vector2(w * 0.51, h * 0.475)
		var right := _disc_c.x - _disc_d / 2.0 - w * 0.04
		var total := 5 * CARD.y + 4 * 14
		var top := _disc_c.y - (total + 46) / 2.0
		var cw := clampf(right - w * 0.05 - 50, 200, CARD.x)
		for i in _card_nodes.size():
			_card_nodes[i].size = Vector2(cw, CARD.y)
			_card_nodes[i].position = Vector2(right - ARC[i] - cw, top + i * (CARD.y + 14))
		var bs := _bag.get_combined_minimum_size()
		_bag.size = bs
		_bag.position = Vector2(right - bs.x, top + total + 22)
		var tx := _disc_c.x + _disc_d / 2.0 + w * 0.045
		var ttop := _disc_c.y - (4 * TILE.y + 3 * 12) / 2.0
		for i in _tile_nodes.size():
			_tile_nodes[i].size = TILE
			_tile_nodes[i].position = Vector2(tx + (i % 2) * (TILE.x + 12), ttop + int(i / 2) * (TILE.y + 12) + (14 if i % 2 == 0 else 0))
		_badge.position = Vector2(34, h - 26 - 86)
		_badge.size = Vector2(300, 86)
		custom_minimum_size.y = 0
	_disc.size = Vector2(_disc_d, _disc_d)
	var bw := maxf(_disc_d * 0.43, 236.0) if not _compact else minf(w * 0.94, 520) / 2.0 - 5
	var bh := 54.0 if _compact else 64.0
	var by := _disc_c.y + _disc_d / 2.0 + _disc_d * 0.04 - bh
	_start.size = Vector2(bw, bh)
	_lan.size = Vector2(bw, bh)
	_start.position = Vector2(_disc_c.x - bw - 5, by)
	_lan.position = Vector2(_disc_c.x + 5, by)
	_place_groups()
	(get_meta("field") as Control).queue_redraw()
	_hud.queue_redraw()
	for b in _card_nodes + _tile_nodes:
		b.queue_redraw()


func _enter() -> void:
	if not _motion():
		return
	var fade := func(node: CanvasItem, delay: float, dur: float, from: Vector2) -> void:
		node.modulate.a = 0.0
		var target: Vector2 = (node as Control).position
		(node as Control).position = target + from
		var t := create_tween().set_parallel().set_trans(Tween.TRANS_CUBIC).set_ease(Tween.EASE_OUT)
		t.tween_property(node, "modulate:a", 1.0, dur).set_delay(delay)
		t.tween_property(node, "position", target, dur).set_delay(delay)
	fade.call(_hud, 0.0, 0.5, Vector2.ZERO)
	for i in _card_nodes.size():
		fade.call(_card_nodes[i], 0.12 + i * 0.06, 0.52, Vector2(-60, 0))
	fade.call(_bag, 0.5, 0.6, Vector2.ZERO)
	for i in _tile_nodes.size():
		fade.call(_tile_nodes[i], 0.16 + i * 0.045, 0.52, Vector2(50, 0))
	fade.call(_start, 0.38, 0.52, Vector2(0, 24))
	fade.call(_lan, 0.38, 0.52, Vector2(0, 24))
	fade.call(_badge, 0.6, 0.6, Vector2.ZERO)
	_disc.modulate.a = 0.0
	_disc.pivot_offset = Vector2(_disc_d, _disc_d) / 2.0
	_disc.scale = Vector2(0.86, 0.86)
	var t := create_tween().set_parallel().set_trans(Tween.TRANS_CUBIC).set_ease(Tween.EASE_OUT)
	t.tween_property(_disc, "modulate:a", 1.0, 0.7)
	t.tween_property(_disc, "scale", Vector2.ONE, 0.7)
