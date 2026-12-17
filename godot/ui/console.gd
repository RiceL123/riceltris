class_name Console
extends Control

const STAGE := Vector2(1600, 900)
const FRAME := Rect2(430, 108, 740, 600)
const PLUS := [[0.03, 0.04], [0.60, 0.07], [0.93, 0.46], [0.28, 0.93], [0.78, 0.95], [0.36, 0.15]]
const BG := Color("101214")
const FACE := Color("e4e3de")
const FACE_HI := Color("f4f3ef")
const CARD_INK := Color("14161a")
const LINE := Color(0.925, 0.933, 0.949, 0.62)
const DIM := Color("8a8d94")
const PANEL := Color("16191c")
const PILL := Color("1b1e22")
const EDGE := Color("3a3e45")
const GRID := Color(0.588, 0.784, 0.941, 0.045)
const SCAN := Color(1, 1, 1, 0.022)
const STROKE := 1.4
const TILES := [["Handling", "settings", "settings:0"], ["Controls", "controls", "settings:1"], ["Skins", "skins", "settings:4"],
	["Sound", "sound", "settings:3"], ["Replays", "replays", "replays"], ["Scoring", "scoring", "scoring"],
	["LAN Room", "lan", "lan"], ["About", "about", "about"]]
const TILT := preload("res://ui/tilt.gdshader")

var app: Node
var pages: Node
var selected := 0
var records := {}
var fitted := true
var _stage: Control
var _brand: Control
var _quick: Array[Button] = []
var _pills: Control
var _bag: Control
var _notice: Button
var _cards: Array[Button] = []
var _frame: Button
var _boards: Array[Attract] = []
var _start: Button
var _lan: Button
var _tiles: Control
var _tile_nodes: Array[Button] = []
var _badge: Control
var _name: LineEdit
var _foot: Control
var _deco: Control
var _side: Control
var _mid: Control
var _hud: Control
var _fx: Control
var _ring: Control
var _ring_rect := Rect2()
var _hovered: Control
var _par := Vector2.ZERO
var _fw := 740.0
var _fw_tween: Tween
var _fx_t := -1.0
var _hoverables: Array[Control] = []
var _last_mouse := Vector2(-1, -1)
var _frame_ref := INF
var _viewing := -1
var _bv: SubViewport
var _bart: Control
var _deep: Control
var _ftilt := Vector2.ZERO
var _face: Control
var _face_tilt := ShaderMaterial.new()
var _deep_tilt := ShaderMaterial.new()
## The lines of text on the frame: where each starts, and the node that carries it through the tilt.
var _texts: Array[DrawLayer] = []
var _text_at := PackedVector2Array()
var _picked := false
var _view := {}
var _live: LiveBoard
var _skins: Array = []
var _skin_data: Array = []
var _skin_i := 0
var _skin_t := 0.0
var _replays: Array = []


func _init(owner_app: Node, owner_pages: Node) -> void:
	app = owner_app
	pages = owner_pages
	selected = pages.home_selected if pages.home_selected >= 0 else app.mode_index()
	_fw = _frame_width()
	set_anchors_preset(Control.PRESET_FULL_RECT)
	mouse_filter = Control.MOUSE_FILTER_PASS
	clip_contents = true


func _ready() -> void:
	records = app.mode_records()
	_stage = Control.new()
	_stage.mouse_filter = Control.MOUSE_FILTER_IGNORE
	add_child(_stage)
	_build_brand()
	_build_pills()
	_build_notice()
	_build_cards()
	_build_frame()
	_build_under()
	_build_tiles()
	_build_badge()
	_foot = _child(Control.new())
	_foot.draw.connect(func() -> void:
		_foot.draw_rect(Rect2(0, 5, 7, 7), Style.GOOD)
		Style.text(_foot, Vector2(15, 13), "P2P · NO SERVER", 11, DIM, Style.MONO, 500, 0.12)
		var x := 15 + Style.text_width("P2P · NO SERVER", 11, Style.MONO, 500, 0.12) + 22
		Style.text(_foot, Vector2(x, 13), "RUST CORE · GODOT", 11, DIM, Style.MONO, 500, 0.12))
	_build_layers()
	resized.connect(_layout)
	_layout()
	_layout.call_deferred()
	_select(selected)
	_enter()


func _layer() -> Control:
	var c := Control.new()
	c.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_stage.add_child(c)
	return c


func _build_layers() -> void:
	_deco = _layer()
	_deco.draw.connect(_draw_deco)
	_side = _layer()
	_mid = _layer()
	_hud = _layer()
	for c in _cards:
		c.reparent(_side, false)
	_tiles.reparent(_side, false)
	for c in [_frame, _start, _lan]:
		(c as Control).reparent(_mid, false)
	for c in [_brand, _pills, _notice, _badge, _foot] + _quick:
		(c as Control).reparent(_hud, false)
	_ring = _layer()
	_ring.draw.connect(_draw_ring)


func _track_hover(b: Control) -> void:
	_hoverables.append(b)


func _child(c: Control) -> Control:
	c.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_stage.add_child(c)
	return c


func _flat(b: Button) -> void:
	for st in ["normal", "hover", "pressed", "hover_pressed", "disabled", "focus"]:
		b.add_theme_stylebox_override(st, StyleBoxEmpty.new())
	b.focus_mode = Control.FOCUS_ALL
	b.mouse_default_cursor_shape = Control.CURSOR_POINTING_HAND


func _button(draw_fn: Callable, on_press: Callable) -> Button:
	var b := Button.new()
	_flat(b)
	# Drawn on a child: a Control redraws itself when it is scaled, and the tilt scales these on every frame.
	var art := Control.new()
	art.mouse_filter = Control.MOUSE_FILTER_IGNORE
	art.set_anchors_preset(Control.PRESET_FULL_RECT)
	art.draw.connect(func() -> void: draw_fn.call(art, b))
	b.add_child(art)
	var spot := _hoverables.size()
	for sig in [b.pressed, b.focus_entered]:
		sig.connect(func() -> void: pages.home_spot = spot)
	b.pressed.connect(on_press)
	for sig in [b.mouse_entered, b.mouse_exited, b.focus_entered, b.focus_exited]:
		sig.connect(art.queue_redraw)
	_track_hover(b)
	_stage.add_child(b)
	return b


func _repaint(b: Button) -> void:
	(b.get_child(0) as Control).queue_redraw()


func _fill(ci: CanvasItem, pts: PackedVector2Array, col: Color) -> void:
	if not Geometry2D.triangulate_polygon(pts).is_empty():
		ci.draw_colored_polygon(pts, col)


func _hot(b: Button) -> bool:
	return b.is_hovered() or b.has_focus()


func _draw() -> void:
	draw_rect(Rect2(Vector2.ZERO, size), BG)
	var y := 0.0
	while y < size.y:
		draw_rect(Rect2(0, y, size.x, 1), SCAN)
		y += 3
	var x := 0.0
	while x < size.x:
		draw_rect(Rect2(x, 0, 1, size.y), GRID)
		x += 96
	y = 0.0
	while y < size.y:
		draw_rect(Rect2(0, y, size.x, 1), GRID)
		y += 96


func _draw_deco() -> void:
	if not fitted:
		return
	for p in PLUS:
		var c := Vector2(p[0], p[1]) * STAGE
		_deco.draw_rect(Rect2(c.x, c.y + 7, 15, 1), Color(1, 1, 1, 0.4))
		_deco.draw_rect(Rect2(c.x + 7, c.y, 1, 15), Color(1, 1, 1, 0.4))
	_deco.draw_rect(Rect2(180.5, 40.5, 1239, 819), Color(1, 1, 1, 0.07), false, 1.0)
	_dashed(Rect2(300.5, 90.5, 999, 719), Color(0.992, 0.459, 0, 0.18))


func _dashed(r: Rect2, col: Color) -> void:
	for edge in [[r.position, Vector2(r.end.x, r.position.y)], [Vector2(r.end.x, r.position.y), r.end],
			[r.end, Vector2(r.position.x, r.end.y)], [Vector2(r.position.x, r.end.y), r.position]]:
		_deco.draw_dashed_line(edge[0], edge[1], col, 1.0, 3.0)


func _build_brand() -> void:
	var version: String = RiceltrisGame.about().version
	_brand = _child(Control.new())
	_brand.draw.connect(func() -> void:
		var h := _brand.size.y
		var top := (h - 32) / 2.0
		_brand.draw_rect(Rect2(0, top, 42, 32), Style.YELLOW)
		for cell in [[1, 0], [0, 1], [1, 1], [2, 1]]:
			_brand.draw_rect(Rect2(7 + cell[0] * 10, top + 7 + cell[1] * 10, 8, 8), Style.INK)
		var fs := 26 if fitted else 20
		Style.text(_brand, Vector2(54, h / 2.0 + Style.baseline(fs, Style.DISPLAY, 700)), "RICELTRIS", fs, Color("eceef0"), Style.DISPLAY, 700, 0.16)
		if size.x < 560:
			return
		var x := 54 + Style.text_width("RICELTRIS", fs, Style.DISPLAY, 700, 0.16) + 12
		Style.text(_brand, Vector2(x, h / 2.0 + Style.baseline(11, Style.MONO, 500)), "v" + version, 11, DIM, Style.MONO, 500, 0.1))
	for q in [["settings", "settings:0", "Settings"], ["replays", "replays", "Replays"], ["about", "about", "About"],
			["search", "", "Search"]]:
		var b := _button(func(ci: Control, btn: Button) -> void:
			var col := Style.YELLOW if _hot(btn) else Color("f2f2ee")
			var k := btn.size.x * 34.0 / 52.0
			Icons.line(ci, q[0], Rect2((btn.size - Vector2(k, k)) / 2.0, Vector2(k, k)), col, STROKE)
			ci.draw_rect(Rect2(0, btn.size.y - 2, btn.size.x, 2), Style.YELLOW if _hot(btn) else Color(1, 1, 1, 0.35)),
			func() -> void: app.open_search() if q[0] == "search" else _go(q[1]))
		b.tooltip_text = q[2]
		_quick.append(b)


func _brand_width() -> float:
	return 54 + Style.text_width("RICELTRIS", 26 if fitted else 20, Style.DISPLAY, 700, 0.16) + 12 + Style.text_width("v0.0.0", 11, Style.MONO, 500, 0.1)


func _build_pills() -> void:
	_pills = _child(Control.new())
	_pills.draw.connect(func() -> void:
		for p in _pill_rects():
			var r: Rect2 = p[0]
			var pts := PackedVector2Array([r.position + Vector2(10, 0), Vector2(r.end.x, r.position.y), r.end, Vector2(r.position.x, r.end.y),
				r.position + Vector2(0, 10)])
			_fill(_pills, pts, PILL)
			_pills.draw_polyline(pts + PackedVector2Array([pts[0]]), EDGE, 1.0)
			var y := r.get_center().y
			Style.text(_pills, Vector2(r.position.x + 12, y + Style.baseline(11, Style.MONO, 600)), p[1], 11, DIM, Style.MONO, 600, 0.16)
			if p[2] != "":
				var x := r.position.x + 12 + Style.text_width(p[1], 11, Style.MONO, 600, 0.16) + 10
				Style.text(_pills, Vector2(x, y + Style.baseline(20, Style.MONO, 600)), p[2], 20, Color.WHITE, Style.MONO, 600))
	_bag = _dark_seg(["7", "14", "Rnd"], int(app.cfg.randomizer), func(i: int) -> void: app.set_setting("randomizer", i))
	_pills.add_child(_bag)


func _pill_values() -> Array:
	var r: Dictionary = records.get(app.MODES[selected].key, {"runs": 0, "last": ""})
	var total := 0
	for k in records:
		total += int(records[k].runs)
	var last: String = r.last if r.last != "" else "—"
	if Style.text_width(last, 20, Style.MONO, 600) > 220:
		last = last.left(14) + "…"
	return [["LAST", last], ["RUNS", str(total)], ["BAG", ""]]


func _pill_rects() -> Array:
	var out := []
	var vals := _pill_values()
	var widths: Array[float] = []
	for v in vals:
		var w := 12 + Style.text_width(v[0], 11, Style.MONO, 600, 0.16) + 10 + 16
		w += _bag.get_combined_minimum_size().x if v[0] == "BAG" else Style.text_width(v[1], 20, Style.MONO, 600)
		widths.append(w)
	var rows: Array = [[]]
	var line_w := 0.0
	for i in vals.size():
		if line_w > 0 and line_w + 14 + widths[i] > _pills.size.x:
			rows.append([])
			line_w = 0.0
		rows[-1].append(i)
		line_w += (14.0 if line_w > 0 else 0.0) + widths[i]
	for r in rows.size():
		var total := 0.0
		for i in rows[r]:
			total += widths[i]
		total += 14 * (rows[r].size() - 1)
		var x := (_pills.size.x - total) / 2.0
		for i in rows[r]:
			out.append([Rect2(x, r * 54, widths[i], 40), vals[i][0], vals[i][1]])
			x += widths[i] + 14
	return out


func _pills_height() -> float:
	var rects := _pill_rects()
	return (rects[-1][0] as Rect2).end.y


func _dark_seg(labels: Array, current: int, on_pick: Callable) -> Control:
	var wrap := PanelContainer.new()
	wrap.add_theme_stylebox_override("panel", Style.box(Color("121417"), Color("4a4e56"), 1, Vector2(1, 1)))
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
		b.add_theme_font_override("font", Style.font(Style.DISPLAY, 600, Style.em(13, 0.08)))
		b.add_theme_font_size_override("font_size", 13)
		for st in ["normal", "hover", "pressed", "hover_pressed"]:
			var bg := Color(0, 0, 0, 0)
			if st == "hover":
				bg = Color("24262b")
			elif st != "normal":
				bg = Style.YELLOW
			var s := Style.box(bg, EDGE, 0, Vector2(10, 3))
			s.content_margin_top = 4
			s.border_width_right = 0 if i == labels.size() - 1 else 1
			b.add_theme_stylebox_override(st, s)
		b.add_theme_stylebox_override("focus", Style.outline(Style.YELLOW, 2, 1.0))
		for c in ["font_color", "font_hover_color", "font_focus_color"]:
			b.add_theme_color_override(c, Color("cfd1d5"))
		b.add_theme_color_override("font_pressed_color", Style.INK)
		b.add_theme_color_override("font_hover_pressed_color", Style.INK)
		b.pressed.connect(func() -> void: on_pick.call(i))
		_track_hover(b)
		row.add_child(b)
	return wrap


func _build_notice() -> void:
	var live: bool = app.has_game_to_resume()
	var tag := "IN PROGRESS" if live else "LAN"
	var title := "RESUME" if live else "PLAY A FRIEND"
	var sub: String = app.resume_summary() if live else "One room code, no server"
	_notice = _button(func(ci: Control, b: Button) -> void:
		var r := Rect2(Vector2.ZERO, b.size)
		ci.draw_rect(r, PANEL)
		var k := 0.0
		while k < r.size.x + r.size.y:
			ci.draw_line(Vector2(maxf(0, k - r.size.y), minf(r.size.y, k)), Vector2(minf(r.size.x, k), maxf(0, k - r.size.x)), Color(1, 1, 1, 0.03), 2.0)
			k += 9
		var edge := Style.YELLOW if live or _hot(b) else Color("56595f")
		ci.draw_rect(r.grow(-1), edge, false, 2.0)
		var tw := Style.text_width(tag, 11, Style.DISPLAY, 700, 0.14) + 20
		ci.draw_rect(Rect2(0, 0, tw, 19), Style.YELLOW if live else Color("c8202e"))
		Style.text(ci, Vector2(10, 9.5 + Style.baseline(11, Style.DISPLAY, 700)), tag, 11, Style.INK if live else Color.WHITE, Style.DISPLAY, 700, 0.14)
		Style.text(ci, Vector2(22, 42 + Style.baseline(24, Style.DISPLAY, 700)), title, 24, Color.WHITE, Style.DISPLAY, 700, 0.06)
		Style.text(ci, Vector2(22, 66 + Style.baseline(12, Style.MONO, 500)), sub, 12, DIM, Style.MONO, 500, 0.06),
		func() -> void:
			if live:
				app.resume()
			else:
				pages.show_page("lan"))


func _build_cards() -> void:
	for i in app.MODES.size():
		var b := _button(func(ci: Control, btn: Button) -> void: _draw_card(ci, btn, i), func() -> void:
			if selected == i:
				app.start_mode(i)
			else:
				_select(i))
		b.focus_entered.connect(func() -> void: _select(i))
		if app.MODES[i].has("short"):
			b.tooltip_text = app.MODES[i].name
		_cards.append(b)


func _card_left(i: int) -> float:
	return 70.0 - i * 34.0 + i * i * 9.0


func _draw_card(ci: Control, b: Button, i: int) -> void:
	var m: Dictionary = app.MODES[i]
	var on := selected == i
	var hot := _hot(b)
	var d := Vector2(-2, -3) if hot and not app.reduced_motion else Vector2.ZERO
	var w := b.size.x
	var h := b.size.y
	if fitted:
		var cable := 60.0 + i * 34.0 - i * i * 9.0
		var col := Color(1, 0.871, 0, 0.7) if on else Color(1, 1, 1, 0.3)
		var y := h / 2.0 - 6
		while y < h / 2.0 + 7:
			ci.draw_rect(Rect2(w - 22, y, cable, 1), col)
			y += 4
	var pts := PackedVector2Array([Vector2(w * 0.14, 0) + d, Vector2(w, 0) + d, Vector2(w * 0.86, h) + d, Vector2(0, h) + d])
	_fill(ci, pts, Style.YELLOW if on else (FACE_HI if hot else FACE))
	var y2 := 0.0
	while y2 < h:
		var t := y2 / h
		ci.draw_line(Vector2(w * 0.14 * (1 - t), y2) + d, Vector2(w - w * 0.14 * t, y2) + d, Color(0, 0, 0, 0.035), 1.0)
		y2 += 4
	var inset := 18.0
	for ly in [8.0, h - 10.0]:
		var t: float = ly / h
		ci.draw_rect(Rect2(Vector2(maxf(inset, w * 0.14 * (1 - t)), ly) + d, Vector2(minf(w - inset, w - w * 0.14 * t) - maxf(inset, w * 0.14 * (1 - t)), 2)),
			Color(0.078, 0.086, 0.102, 0.14))
	var compact := not fitted
	var icon := 28.0 if compact else 46.0
	var left := 28.0 if compact else 52.0
	var ink := Style.INK if on else CARD_INK
	Icons.line(ci, m.icon, Rect2(Vector2(left, (h - icon) / 2.0) + d, Vector2(icon, icon)), ink, STROKE)
	var fs := 19 if compact else 28
	var name_x := left + (30.0 if compact else 54.0) + (10.0 if compact else 14.0)
	var label := str(m.get("short", m.name)).to_upper()
	Style.text(ci, Vector2(name_x, h / 2.0 + Style.baseline(fs, Style.DISPLAY, 700)) + d, label, fs, ink, Style.DISPLAY, 700, 0.08)
	var key := str(i + 1)
	var kx := w - (24.0 if compact else 44.0) - Style.text_width(key, 12, Style.MONO, 600)
	if kx > name_x + Style.text_width(label, fs, Style.DISPLAY, 700, 0.08) + 8:
		Style.text(ci, Vector2(kx, h / 2.0 + Style.baseline(12, Style.MONO, 600)) + d, key, 12, Style.INK if on else Color("6d7077"), Style.MONO, 600)


func _build_frame() -> void:
	_frame = _button(_draw_frame, _activate_frame)
	_frame.tooltip_text = "Start the selected mode"
	_face_tilt.shader = TILT
	_deep_tilt.shader = TILT
	_face = _frame.get_child(0)
	_face.material = _face_tilt
	_bv = SubViewport.new()
	_bv.transparent_bg = true
	_bv.disable_3d = true
	_bv.gui_disable_input = true
	_bart = Control.new()
	_bart.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_bart.draw.connect(_draw_boards_art)
	_bart.draw.connect(_refresh_boards)
	_bv.add_child(_bart)
	_deep = Control.new()
	_deep.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_deep.material = _deep_tilt
	_deep.draw.connect(_draw_deep)
	_deep.add_child(_bv)
	_frame.add_child(_deep)
	_fx = Control.new()
	_fx.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_fx.material = _face_tilt
	_fx.draw.connect(_draw_fx)
	_frame.add_child(_fx)
	visibility_changed.connect(_sync_boards_view)
	for k in 2:
		var a := Attract.new(app)
		a.draw.connect(_refresh_boards)
		_bart.add_child(a)
		_boards.append(a)


func _board_rects() -> Array:
	var w := _frame.size.x
	var versus: bool = app.MODES[selected].key == "versus"
	var viewing := _viewing >= 0
	if viewing and not _view_has_board():
		return []
	var box := _boards_box()
	var gap := 40.0 if fitted else 18.0
	var vs_w := Style.text_width("VS", 44 if fitted else 28, Style.DISPLAY, 700, 0.06)
	var bh := box.size.y
	var bw := bh / 2.0
	if not fitted:
		bw = w * (0.36 if versus or viewing else 0.44)
		bh = bw * 2.0
		if bh > box.size.y:
			bh = box.size.y
			bw = bh / 2.0
	var cy := box.get_center().y
	if not versus and not viewing:
		return [Rect2((w - bw) / 2.0, cy - bh / 2.0, bw, bh)]
	var total := bw * 2 + vs_w + gap * 2
	var x := (w - total) / 2.0
	if viewing:
		return [Rect2(maxf(22.0 if fitted else 14.0, x), cy - bh / 2.0, bw, bh)]
	return [Rect2(x, cy - bh / 2.0, bw, bh), Rect2(x + bw + gap * 2 + vs_w, cy - bh / 2.0, bw, bh)]


func _draw_frame(ci: Control, b: Button) -> void:
	_text_at.clear()
	var hot := _hot(b)
	var w := b.size.x
	var h := b.size.y
	_prect(ci, Rect2(-11, -11, w + 22, h + 22), LINE, false, 2.0)
	_prect(ci, Rect2(w * 0.28, -16, w * 0.44, 6), LINE)
	var my := h / 2.0
	_fill(ci, PackedVector2Array([Vector2(-34, my - 12), Vector2(-22, my), Vector2(-34, my + 12)]), Style.YELLOW)
	_fill(ci, PackedVector2Array([Vector2(w + 34, my - 12), Vector2(w + 22, my), Vector2(w + 34, my + 12)]), Style.YELLOW)
	_prect(ci, Rect2(0, 0, w, h), Color("08090b"))
	var y := 0.0
	while y < h:
		_prect(ci, Rect2(0, y, w, 1), Color(1, 1, 1, 0.025))
		y += 3
	var x := 0.0
	while x < w:
		_prect(ci, Rect2(x, 0, 1, h), Color(0.588, 0.824, 1, 0.05))
		x += 58
	y = 0.0
	while y < h:
		_prect(ci, Rect2(0, y, w, 1), Color(0.588, 0.824, 1, 0.05))
		y += 58
	_prect(ci, Rect2(0.5, 0.5, w - 1, h - 1), Color("5a5d66") if hot else Color("2e3238"), false, 1.0)
	var m: Dictionary = app.MODES[selected]
	var versus: bool = m.key == "versus"
	var viewing := _viewing >= 0
	if viewing:
		_draw_view(ci, b)
	var nfs := 30 if fitted else 22
	var hx := 22.0 if fitted else 14.0
	var hy := (16.0 if fitted else 12.0) + nfs * 0.85
	var nm := str(TILES[_viewing][0] if viewing else m.name).to_upper()
	var desc: String = _view.desc if viewing else m.sub
	_ptext(Vector2(hx, hy), nm, nfs, Color("eceef0"), Style.DISPLAY, 700, 0.08)
	if fitted and not _wide_frame():
		var sy := hy + 4 + 11
		for line in _wrap(desc, 11, w - hx * 2):
			_ptext(Vector2(hx, sy), line, 11, DIM, Style.MONO, 500, 0.04)
			sy += 15
	elif fitted:
		var sx := hx + Style.text_width(nm, nfs, Style.DISPLAY, 700, 0.08) + 14
		var sub := _fit(desc, 12, Style.MONO, 500, 0.04, w - 22 - sx)
		_ptext(Vector2(sx, hy), sub, 12, DIM, Style.MONO, 500, 0.04)
	var pfs := 12 if fitted else 10
	var hint := "CLICK TO OPEN" if viewing else "CLICK THE BOARD TO PLAY"
	var hw := Style.text_width(hint, pfs, Style.MONO, 600, 0.16)
	var px := w - (18.0 if fitted else 12.0) - hw
	if fitted and not _wide_frame():
		px = (w - hw - 20) / 2.0 + 20
	var py := h - (14.0 if fitted else 10.0) - 8
	var hc := Style.YELLOW if hot else DIM
	_ptext(Vector2(px, py + Style.baseline(pfs, Style.MONO, 600)), hint, pfs, hc, Style.MONO, 600, 0.16)
	_fill(ci, PackedVector2Array([Vector2(px - 20, py - 6), Vector2(px - 10, py), Vector2(px - 20, py + 6)]), Style.YELLOW)
	for t in _texts:
		t.settle()
	_place_tilt()


func _build_under() -> void:
	_start = _button(func(ci: Control, b: Button) -> void: _draw_go(ci, b, "START", "ENTER", app.MODES[selected].icon, false),
		func() -> void: app.start_mode(selected))
	_lan = _button(func(ci: Control, b: Button) -> void: _draw_go(ci, b, "LAN ROOM", "L", "lan", true), func() -> void: pages.show_page("lan"))


func _draw_go(ci: Control, b: Button, text: String, key: String, icon_name: String, alt: bool) -> void:
	var w := b.size.x
	var h := b.size.y
	var pts := PackedVector2Array([Vector2.ZERO, Vector2(w, 0), Vector2(w - 26, h), Vector2(0, h)]) if alt \
		else PackedVector2Array([Vector2.ZERO, Vector2(w, 0), Vector2(w, h), Vector2(26, h)])
	_fill(ci, pts, Color("fff066") if _hot(b) else Style.YELLOW)
	var lip := PackedVector2Array([Vector2(0, h - 5), Vector2(w - 26 * 5.0 / h, h - 5), pts[2], pts[3]]) if alt \
		else PackedVector2Array([Vector2(26 * (h - 5) / h, h - 5), Vector2(w, h - 5), pts[2], pts[3]])
	_fill(ci, lip, Color("b89f00"))
	var compact := not fitted
	var icon := 26.0 if compact else 34.0
	var fs := 18 if compact else 26
	var x := (16.0 if alt else 30.0) if compact else (30.0 if alt else 46.0)
	var cy := (h - 5) / 2.0
	Icons.line(ci, icon_name, Rect2(Vector2(x, cy - icon / 2.0), Vector2(icon, icon)), Style.INK, STROKE)
	x += icon + (10.0 if compact else 14.0)
	Style.text(ci, Vector2(x, cy + Style.baseline(fs, Style.DISPLAY, 700)), text, fs, Style.INK, Style.DISPLAY, 700, 0.1)
	if not compact:
		var kw := Style.text_width(key, 11, Style.MONO, 600) + 12
		var kx := w - (46.0 if alt else 30.0) - kw
		ci.draw_rect(Rect2(kx, cy - 9, kw, 18), Style.INK)
		Style.text(ci, Vector2(kx, cy + Style.baseline(11, Style.MONO, 600)), key, 11, Style.YELLOW, Style.MONO, 600, 0.0, HORIZONTAL_ALIGNMENT_CENTER, kw)


func _build_tiles() -> void:
	_tiles = _child(Control.new())
	for i in TILES.size():
		var t: Array = TILES[i]
		var b := _button(func(ci: Control, btn: Button) -> void: _draw_tile(ci, btn, t), func() -> void: _go(t[2]))
		_stage.remove_child(b)
		_tiles.add_child(b)
		_tile_nodes.append(b)


func _go(target: String) -> void:
	if target.begins_with("settings:"):
		pages.settings_tab = int(target.get_slice(":", 1))
		pages.show_page("settings")
	else:
		pages.show_page(target)


func _draw_tile(ci: Control, b: Button, t: Array) -> void:
	var hot := _hot(b)
	var dy := -4.0 if hot and not app.reduced_motion else 0.0
	var w := b.size.x
	var h := b.size.y
	var c := 14.0
	var pts := PackedVector2Array([Vector2(0, dy), Vector2(w - c, dy), Vector2(w, c + dy), Vector2(w, h + dy), Vector2(c, h + dy), Vector2(0, h - c + dy)])
	_fill(ci, pts, FACE_HI if hot else FACE)
	var y := 0.0
	while y < h:
		var x0 := c - y if y > h - c else 0.0
		var x1 := w - (c - y if y < c else 0.0)
		ci.draw_line(Vector2(maxf(0, x0), y + dy), Vector2(x1, y + dy), Color(0, 0, 0, 0.03), 1.0)
		y += 4
	ci.draw_polyline(pts + PackedVector2Array([pts[0]]), Color(0.078, 0.086, 0.102, 0.1), 2.0)
	var icon := 44.0
	var fs := 15
	var top := (h - icon - 10 - fs) / 2.0 + dy
	Icons.line(ci, t[1], Rect2(Vector2((w - icon) / 2.0, top), Vector2(icon, icon)), CARD_INK, STROKE)
	Style.text(ci, Vector2(0, top + icon + 10 + fs * 0.8), str(t[0]).to_upper(), fs, CARD_INK, Style.DISPLAY, 700, 0.1, HORIZONTAL_ALIGNMENT_CENTER, w)


func _build_badge() -> void:
	_badge = _child(Control.new())
	_badge.draw.connect(func() -> void:
		var w := _badge.size.x
		var h := _badge.size.y
		var pts := PackedVector2Array([Vector2.ZERO, Vector2(w - 22, 0), Vector2(w, 22), Vector2(w, h), Vector2(0, h)])
		_fill(_badge, pts, PANEL)
		_badge.draw_polyline(pts + PackedVector2Array([pts[0]]), EDGE, 1.0)
		var av := Rect2(18, (h - 64) / 2.0, 64, 64)
		_badge.draw_rect(av, Color("0c0d0f"))
		_badge.draw_rect(av.grow(-0.5), Color("4a4d55"), false, 1.0)
		var cells := RiceltrisGame.piece_cells(6)
		for k in range(0, cells.size(), 2):
			app.draw_block(_badge, Rect2(av.position + Vector2(8 + cells[k] * 12, 20 + cells[k + 1] * 12), Vector2(12, 12)), 6)
		Style.text(_badge, Vector2(96, av.position.y + 14), "PLAYER", 10, DIM, Style.MONO, 500, 0.16)
		_badge.draw_rect(Rect2(96, av.position.y + 56, (w - 96 - 18) * 0.7, 3), Style.YELLOW))
	_name = LineEdit.new()
	_name.text = app.player_name()
	_name.max_length = 16
	_name.flat = true
	_name.add_theme_font_override("font", Style.font(Style.DISPLAY, 700, Style.em(28, 0.04)))
	_name.add_theme_font_size_override("font_size", 28)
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
		_name.text = app.player_name()
		_face.queue_redraw())
	_badge.add_child(_name)


func _select(i: int) -> void:
	var first := not _picked
	_picked = true
	var changed: bool = i != selected or first
	var swept: bool = i != selected and not first
	selected = i
	pages.home_selected = i
	for b in _cards:
		_repaint(b)
	_repaint(_start)
	_pills.queue_redraw()
	if changed:
		var m: Dictionary = app.MODES[i]
		for k in 2:
			_boards[k].deal(7 if k == 0 and m.art == "cheese" else 0)
	_resize_frame(not first)
	if swept:
		_sweep()
	_place_boards()


func _frame_width() -> float:
	return 740.0 if app.MODES[selected].key == "versus" or _viewing >= 0 else 380.0


func _resize_frame(animate: bool) -> void:
	var want := _frame_width()
	if _fw_tween:
		_fw_tween.kill()
	if animate and fitted and not app.reduced_motion and want != _fw:
		_fw_tween = create_tween().set_trans(Tween.TRANS_CUBIC).set_ease(Tween.EASE_OUT)
		_fw_tween.tween_method(_set_frame_width, _fw, want, 0.5)
	else:
		_set_frame_width(want)


func _set_frame_width(v: float) -> void:
	_fw = v
	if fitted:
		_place_hug()
		_place_boards()


func _place_hug() -> void:
	_frame.position.x = STAGE.x / 2.0 - _fw / 2.0
	_frame.size.x = _fw
	_frame.pivot_offset = _frame.size / 2.0
	for i in _cards.size():
		_cards[i].position.x = 410.0 - _fw / 2.0 + _card_left(i)
	_tiles.position.x = 822.0 + _fw / 2.0
	var uw := maxf(580.0, _fw - 100.0)
	var bw := (uw - 6.0) / 2.0
	_start.position = Vector2(STAGE.x / 2.0 - uw / 2.0, 734)
	_start.size = Vector2(bw, 76)
	_lan.position = Vector2(STAGE.x / 2.0 - uw / 2.0 + bw + 6.0, 734)
	_lan.size = Vector2(bw, 76)
	_repaint(_start)
	_repaint(_lan)


func _sweep() -> void:
	if app.reduced_motion or (_fx_t >= 0.0 and _fx_t < 0.05):
		return
	_fx_t = 0.0
	app.play_cue("menu", 0)


func _place_boards() -> void:
	var rects := _board_rects()
	for k in 2:
		_boards[k].visible = k < rects.size() and not (k == 0 and _live != null)
		if k < rects.size():
			var r: Rect2 = rects[k]
			var room := 0.0
			if rects.size() == 1 and _viewing < 0:
				room = clampf(minf(r.position.x, _frame.size.x - r.end.x) - 14.0, 0.0, r.size.x * 0.45)
			_boards[k].side = room
			_boards[k].position = r.position - Vector2(room, 0)
			_boards[k].size = r.size + Vector2(room * 2.0, 0)
	if _live and not rects.is_empty():
		_live.position = (rects[0] as Rect2).position
		_live.size = (rects[0] as Rect2).size
	_deep.size = _frame.size
	_fx.size = _frame.size
	_bart.size = _frame.size
	var k := clampf(_frame.get_global_transform_with_canvas().get_scale().x, 0.5, 3.0)
	_bv.size = Vector2i((_frame.size * k).ceil()).max(Vector2i.ONE)
	_bart.scale = Vector2(k, k)
	_sync_boards_view()
	_bart.queue_redraw()
	_deep.queue_redraw()
	_face.queue_redraw()


func _sync_boards_view() -> void:
	if _bv == null:
		return
	var on := is_visible_in_tree() and (_viewing < 0 or _view_has_board())
	_bart.visible = on
	if on:
		_refresh_boards()


## Renders the boards behind the frame once more. Between changes the last picture is kept.
func _refresh_boards() -> void:
	_bv.render_target_update_mode = SubViewport.UPDATE_ONCE


func _persp(p: Vector2, c: Vector2, ay: float, ax: float, dist: float) -> Vector2:
	var d := p - c
	var y1 := d.y * cos(ax)
	var z1 := d.y * sin(ax)
	var x2 := d.x * cos(ay) + z1 * sin(ay)
	var z2 := -d.x * sin(ay) + z1 * cos(ay)
	return c + Vector2(x2, y1) * (dist / (dist - z2))


func _fp(p: Vector2) -> Vector2:
	if _ftilt == Vector2.ZERO:
		return p
	return _persp(p, _frame.size / 2.0, _ftilt.x, _ftilt.y, 1600.0)


func _prect(ci: CanvasItem, r: Rect2, col: Color, filled := true, width := 1.0) -> void:
	if filled:
		ci.draw_rect(r, col)
	else:
		ci.draw_polyline(PackedVector2Array([r.position, Vector2(r.end.x, r.position.y), r.end, Vector2(r.position.x, r.end.y), r.position]),
			col, width)


func _ptext(pos: Vector2, text: String, fs: int, col: Color, family: int, weight: int, tracking := 0.0) -> void:
	if _text_at.size() == _texts.size():
		_texts.append(DrawLayer.under(_face))
	_texts[_text_at.size()].put(Style.text, [Vector2.ZERO, text, fs, col, family, weight, tracking])
	_text_at.append(pos)


## Turns the frame and everything on it to the current tilt, without drawing any of it again.
func _place_tilt() -> void:
	var centre := _frame.size / 2.0
	for m: ShaderMaterial in [_face_tilt, _deep_tilt]:
		m.set_shader_parameter("centre", centre)
		m.set_shader_parameter("tilt", _ftilt)
	_deep_tilt.set_shader_parameter("far_centre", _boards_box().get_center())
	_deep_tilt.set_shader_parameter("far_tilt", Vector2(deg_to_rad(2.0 * _par.x), deg_to_rad(-1.4 * _par.y)))
	_deep_tilt.set_shader_parameter("far_shift", Vector2(_par.x * -26, _par.y * -18))
	for i in _text_at.size():
		var p := _text_at[i]
		var q := _fp(p)
		_texts[i].transform = Transform2D(_fp(p + Vector2(1, 0)) - q, _fp(p + Vector2(0, 1)) - q, q)


func _boards_box() -> Rect2:
	var top := (64.0 if _wide_frame() else 92.0) if fitted else 48.0
	var bottom := 58.0 if fitted else 54.0
	return Rect2(0, top, _frame.size.x, _frame.size.y - top - bottom)


func _draw_boards_art() -> void:
	var rects := _board_rects()
	for r in rects:
		_bart.draw_rect(r, Color(0, 0, 0, 0.5))
		_bart.draw_rect(r.grow(0.5), Color("33373e"), false, 1.0)
	var tags: Array = []
	if _viewing >= 0:
		if rects.is_empty():
			return
		tags = [[rects[0], _view_tag(), _viewing == 6]]
	elif app.MODES[selected].key == "versus":
		tags = [[rects[0], app.player_name().to_upper(), false], [rects[1], "COLD CLEAR", true]]
		var vfs := 44 if fitted else 28
		var mid: float = (rects[0].end.x + rects[1].position.x) / 2.0
		Style.text(_bart, Vector2(mid - 60, rects[0].get_center().y + Style.baseline(vfs, Style.DISPLAY, 700)), "VS", vfs, Style.YELLOW, Style.DISPLAY, 700, 0.06,
			HORIZONTAL_ALIGNMENT_CENTER, 120)
	for t in tags:
		var r: Rect2 = t[0]
		var label: String = t[1]
		var tw := Style.text_width(label, 12, Style.DISPLAY, 700, 0.14) + 20
		_bart.draw_rect(Rect2(r.position.x - 1, r.end.y + 6, tw, 20), Style.YELLOW if t[2] else Color("eceae4"))
		Style.text(_bart, Vector2(r.position.x + 9, r.end.y + 16 + Style.baseline(12, Style.DISPLAY, 700)), label, 12, Style.INK, Style.DISPLAY, 700, 0.14)


func _draw_deep() -> void:
	if not _bart.visible:
		return
	var s := _deep.size
	if s.x <= 0 or s.y <= 0:
		return
	var n := 6
	var uvs := PackedVector2Array()
	var pts := PackedVector2Array()
	var tris := PackedInt32Array()
	for j in n + 1:
		for i in n + 1:
			uvs.append(Vector2(i, j) / n)
			pts.append(uvs[-1] * s)
			if i < n and j < n:
				var a := j * (n + 1) + i
				var b := a + n + 1
				tris.append_array([b, a, a + 1, a + 1, b + 1, b])
	RenderingServer.canvas_item_add_triangle_array(_deep.get_canvas_item(), tris, pts, PackedColorArray([Color.WHITE]), uvs,
		PackedInt32Array(), PackedFloat32Array(), _bv.get_texture().get_rid())


func focus_name() -> void:
	_name.grab_focus()
	_name.select_all()


## Back to the button last used here, or the selected mode.
func focus_spot() -> void:
	var spot: int = pages.home_spot
	if spot >= 0 and spot < _hoverables.size() and not (_hoverables[spot] in _cards) and _hoverables[spot].is_visible_in_tree():
		_hoverables[spot].grab_focus()
		return
	_cards[selected].grab_focus()
	var wrap := get_parent() as ScrollContainer
	if wrap and not fitted:
		wrap.set_deferred("scroll_vertical", 0)


func handle_key(e: InputEventKey) -> bool:
	if _name.has_focus():
		return false
	match e.physical_keycode:
		KEY_ENTER, KEY_KP_ENTER:
			var f := get_viewport().gui_get_focus_owner()
			if f == null or f in _cards or f == _frame:
				app.start_mode(selected)
				return true
		KEY_L:
			pages.show_page("lan")
			return true
		KEY_1, KEY_2, KEY_3, KEY_4, KEY_5, KEY_6, KEY_7, KEY_8, KEY_9:
			var n: int = e.physical_keycode - KEY_1
			if n < _cards.size():
				_cards[n].grab_focus()
				return true
	return false


func _layout() -> void:
	var w := size.x
	var h := size.y
	if w <= 0:
		return
	fitted = w >= 900 and w / maxf(1.0, h) >= 1.15
	if fitted:
		_layout_fitted()
		var s := minf(w / STAGE.x, h / STAGE.y)
		_stage.size = STAGE
		_stage.scale = Vector2(s, s)
		_stage.position = ((size - STAGE * s) / 2.0).floor()
		custom_minimum_size.y = 0
	else:
		var total := _layout_stacked(w)
		_stage.scale = Vector2.ONE
		_stage.position = Vector2.ZERO
		_stage.size = Vector2(w, total)
		custom_minimum_size.y = total
		_par = Vector2.ZERO
	for l in [_deco, _side, _mid, _hud, _ring]:
		(l as Control).size = _stage.size
	_apply_parallax()
	_place_boards()
	queue_redraw()
	_stage.queue_redraw()
	for c in [_stage] + _stage.find_children("*", "Control", true, false):
		(c as CanvasItem).queue_redraw()


func _layout_fitted() -> void:
	_brand.position = Vector2(44, 30)
	_brand.size = Vector2(_brand_width(), 52)
	var qx := 44 + _brand_width() + 34
	for i in _quick.size():
		_quick[i].position = Vector2(qx + i * 66, 30)
		_quick[i].size = Vector2(52, 52)
	_pills.position = Vector2(520, 34)
	_pills.size = Vector2(560, 40)
	_pills.size.y = _pills_height()
	_place_bag()
	_notice.position = Vector2(STAGE.x - 46 - 360, 32)
	_notice.size = Vector2(360, 94)
	for i in _cards.size():
		_cards[i].position.y = 140 + i * 112
		_cards[i].size = Vector2(290, 100)
	_frame.position.y = FRAME.position.y
	_frame.size.y = FRAME.size.y
	_tiles.position.y = 140
	_tiles.size = Vector2(340, 560)
	_place_hug()
	for i in _tile_nodes.size():
		var r := i >> 1
		var c := i & 1
		_tile_nodes[i].position = Vector2(c * 152 + 44 - (r - 1.5) * (r - 1.5) * 19.5, r * 145)
		_tile_nodes[i].size = Vector2(140, 124)
	_badge.size = Vector2(380, 94)
	_badge.position = Vector2(44, STAGE.y - 50 - 94)
	_place_name()
	_foot.position = Vector2(46, STAGE.y - 18 - 18)
	_foot.size = Vector2(400, 18)


func _layout_stacked(w: float) -> float:
	var inner := w - 32
	var y := 18.0
	_brand.position = Vector2(16, y)
	_brand.size = Vector2(_brand_width(), 40)
	for i in _quick.size():
		_quick[i].size = Vector2(40, 40)
		_quick[i].position = Vector2(w - 16 - (_quick.size() - i) * 46 + 6, y)
	y += 40 + 18 + 14 + 12
	var fw := w - 28
	_frame.position = Vector2(14, y)
	_frame.size = Vector2(fw - 28, (fw - 28) * 1.25)
	_frame.position.x = (w - _frame.size.x) / 2.0
	y += _frame.size.y + 22 + 4 + 18
	var bw := (fw - 6) / 2.0
	_start.position = Vector2(14, y)
	_start.size = Vector2(bw, 58)
	_lan.position = Vector2(14 + bw + 6, y)
	_lan.size = Vector2(bw, 58)
	y += 58 + 18
	var cw := (inner - 10) / 2.0
	for i in _cards.size():
		_cards[i].position = Vector2(16 + (i % 2) * (cw + 10), y + int(i / 2) * 76)
		_cards[i].size = Vector2(cw, 66)
	y += 3 * 76 - 10 + 18
	_pills.position = Vector2(16, y)
	_pills.size = Vector2(inner, 40)
	_pills.size.y = _pills_height()
	_place_bag()
	y += _pills.size.y + 18
	var cols := 2 if w < 560 else 4
	var th := 92.0 if w < 560 else 116.0
	var tw := minf(inner, 740)
	var tcw := (tw - 10 * (cols - 1)) / cols
	_tiles.position = Vector2((w - tw) / 2.0, y)
	_tiles.size = Vector2(tw, 0)
	for i in _tile_nodes.size():
		_tile_nodes[i].position = Vector2((i % cols) * (tcw + 10), int(i / cols) * (th + 10))
		_tile_nodes[i].size = Vector2(tcw, th)
	y += (8.0 / cols) * (th + 10) - 10 + 18
	var nw := minf(inner, 380)
	_notice.position = Vector2((w - nw) / 2.0, y)
	_notice.size = Vector2(nw, 94)
	y += 94 + 18
	_badge.size = Vector2(nw, 94)
	_badge.position = Vector2((w - nw) / 2.0, y)
	_place_name()
	y += 94 + 18
	_foot.position = Vector2((w - 330) / 2.0, y)
	_foot.size = Vector2(330, 18)
	return y + 18 + 40


func _place_bag() -> void:
	for p in _pill_rects():
		if p[1] == "BAG":
			var r: Rect2 = p[0]
			var bs := _bag.get_combined_minimum_size()
			_bag.size = bs
			_bag.position = Vector2(r.position.x + 12 + Style.text_width("BAG", 11, Style.MONO, 600, 0.16) + 10, r.get_center().y - bs.y / 2.0)


func _place_name() -> void:
	var h := _name.get_combined_minimum_size().y
	_name.size = Vector2(_badge.size.x - 96 - 18, h)
	_name.position = Vector2(96, (_badge.size.y - 64) / 2.0 + 37 - h / 2.0)


func _enter() -> void:
	if app.reduced_motion or not fitted:
		return
	var fade := func(node: Control, delay: float, dur: float, from: Vector2) -> void:
		node.modulate.a = 0.0
		var target := node.position
		node.position = target + from
		var t := create_tween().set_parallel().set_trans(Tween.TRANS_CUBIC).set_ease(Tween.EASE_OUT)
		t.tween_property(node, "modulate:a", 1.0, dur).set_delay(delay)
		t.tween_property(node, "position", target, dur).set_delay(delay)
	for i in _cards.size():
		fade.call(_cards[i], 0.18 + i * 0.05, 0.45, Vector2(-60, 0))
	for i in _tile_nodes.size():
		fade.call(_tile_nodes[i], 0.22 + (i >> 1) * 0.06, 0.45, Vector2(40, 30))
	for n in [_start, _lan, _pills, _notice, _badge]:
		fade.call(n, 0.3, 0.4, Vector2.ZERO)
	_frame.modulate.a = 0.0
	_frame.pivot_offset = _frame.size / 2.0
	_frame.scale = Vector2(0.94, 0.94)
	var t := create_tween().set_parallel().set_trans(Tween.TRANS_CUBIC).set_ease(Tween.EASE_OUT)
	t.tween_property(_frame, "modulate:a", 1.0, 0.5)
	t.tween_property(_frame, "scale", Vector2.ONE, 0.5)


func _wrap(text: String, fs: int, width: float) -> Array[String]:
	var out: Array[String] = [""]
	for word in text.split(" "):
		var joined: String = word if out[-1] == "" else out[-1] + " " + word
		if out[-1] != "" and Style.text_width(joined, fs, Style.MONO, 500, 0.04) > width:
			out.append(word)
		else:
			out[-1] = joined
	return out


func _input(e: InputEvent) -> void:
	if not is_visible_in_tree() or pages.search_open():
		return
	if e is InputEventMouseMotion:
		var mm := e as InputEventMouseMotion
		if mm.position != _last_mouse:
			_last_mouse = mm.position
			var over := _hover_at(mm.position)
			if over and over != _hovered:
				_hovered = over
				_frame_ref = INF
				if over in _cards:
					_select(_cards.find(over))
		return
	if _name.has_focus():
		return
	if e is InputEventKey and e.pressed and (e as InputEventKey).physical_keycode == KEY_TAB:
		_hovered = null
		return
	for pair in [["ui_left", Vector2.LEFT], ["ui_right", Vector2.RIGHT], ["ui_up", Vector2.UP], ["ui_down", Vector2.DOWN]]:
		if e.is_action_pressed(pair[0], true):
			_nav(pair[1])
			get_viewport().set_input_as_handled()
			return
	if e.is_action_pressed("ui_accept") and _hovered and _hovered.is_visible_in_tree() and _hovered is Button \
			and _hovered != get_viewport().gui_get_focus_owner():
		(_hovered as Button).pressed.emit()
		get_viewport().set_input_as_handled()


func _hover_at(pos: Vector2) -> Control:
	for c in _hoverables:
		if c.is_visible_in_tree():
			var local := c.get_global_transform_with_canvas().affine_inverse() * pos
			if Rect2(Vector2.ZERO, c.size).has_point(local):
				return c
	return null


func _nav_current() -> Control:
	if _hovered and _hovered.is_visible_in_tree():
		return _hovered
	var f := get_viewport().gui_get_focus_owner()
	if f is Button and _stage.is_ancestor_of(f):
		return f
	return null


func _nav_items() -> Array[Control]:
	var out: Array[Control] = []
	for c in _cards:
		out.append(c)
	out.append(_frame)
	for t in _tile_nodes:
		out.append(t)
	out.append_array([_start, _lan, _notice])
	return out


func _gap(lo: float, hi: float, v: float) -> float:
	return lo - v if v < lo else (v - hi if v > hi else 0.0)


func _nav(dir: Vector2) -> void:
	var cur := _nav_current()
	if cur == null:
		cur = _cards[selected]
	_hovered = null
	var n := _cards.size()
	if dir.x == 0 and cur in _cards:
		_cards[(selected + (1 if dir.y > 0 else n - 1)) % n].grab_focus()
		return
	var c := _stage_rect(cur).get_center()
	if cur == _frame and dir.x != 0 and _frame_ref != INF:
		c.y = _frame_ref
	var best: Control = null
	var best_score := INF
	for cand in _nav_items():
		if cand == cur or not cand.is_visible_in_tree():
			continue
		if cur == _frame and dir.x != 0 and not (cand in _cards or cand in _tile_nodes):
			continue
		var r := _stage_rect(cand)
		if (r.get_center() - c).dot(dir) <= 4.0:
			continue
		var along := _gap(r.position.x, r.end.x, c.x) if dir.x != 0 else _gap(r.position.y, r.end.y, c.y)
		var perp := _gap(r.position.y, r.end.y, c.y) if dir.x != 0 else _gap(r.position.x, r.end.x, c.x)
		var score := along + 2.5 * perp
		if score < best_score:
			best_score = score
			best = cand
	if best in _cards and not (cur in _cards):
		var r := _stage_rect(best)
		if cur != _frame or _frame_ref == INF or _gap(r.position.y, r.end.y, c.y) > 0.0:
			best = _cards[selected]
	_frame_ref = c.y if best == _frame and dir.x != 0 else INF
	if best:
		best.grab_focus()


func _stage_rect(t: Control) -> Rect2:
	var xf := _stage.get_global_transform().affine_inverse() * t.get_global_transform()
	return xf * Rect2(Vector2.ZERO, t.size)


func _activate_frame() -> void:
	if _viewing >= 0:
		_tile_nodes[_viewing].pressed.emit()
	else:
		app.start_mode(selected)


func _set_view(i: int) -> void:
	if i == _viewing:
		return
	_viewing = i
	_view = _view_data(i) if i >= 0 else {}
	_enter_view()
	_sweep()
	_resize_frame(true)
	_place_boards()


func _view_data(i: int) -> Dictionary:
	var c: Dictionary = app.cfg
	match i:
		0:
			var sdf := "Instant" if float(c.sdf) >= app.SDF_INSTANT else "%s×" % str(c.sdf)
			return {"desc": "How pieces move when you hold a direction.",
				"rows": [["DAS", "%d ms" % int(c.das)], ["ARR", "%d ms" % int(c.arr)], ["Soft drop", sdf]]}
		1:
			var rows := []
			for a in app.ACTION_ORDER:
				var keys: Array[String] = []
				for ev in InputMap.action_get_events(a):
					if not app.is_pad(ev):
						keys.append(app.event_label(ev))
				rows.append([app.ACTION_LABELS[a], "  ".join(keys) if not keys.is_empty() else "—"])
			return {"desc": "Keyboard and controller bindings.", "rows": rows}
		2:
			_skins = app.skin_choices()
			_skin_data = []
			for v in _skins:
				_skin_data.append(app.skin_data(str(v)))
			return {"desc": "Block style for every board.", "rows": []}
		3:
			var pack: String = c.sound_pack
			return {"desc": "Sound pack, voice and volume.", "rows": [["Volume", "%d%%" % int(c.volume)], ["Voice", app.voice],
				["Pack", "Built in" if pack == "" or pack.begins_with("voice:") else pack]]}
		4:
			_replays = app.replay_entries()
			if _replays.is_empty():
				return {"desc": "Watch, export or delete your recent rounds.", "rows": [["Saved", "0"]],
					"note": "No replays saved yet. Finish a round and it shows up here."}
			var info: Dictionary = _replays[0].info
			var when := int(info.get("date", 0))
			return {"desc": "Watch, export or delete your recent rounds.", "rows": [
				["Played", Time.get_datetime_string_from_unix_time(when, true) if when > 0 else "—"],
				["Mode", str(info.mode)], ["Result", str(info.result) if str(info.result) != "" else "—"],
				["Length", "%.1f s" % (float(info.duration_ms) / 1000.0)], ["Saved", str(_replays.size())]]}
		5:
			var rows := []
			var sc: Dictionary = RiceltrisGame.scoring()
			for r in sc.rows:
				rows.append([r[0], str(r[1])])
			rows.append(["Back-to-back", "+%d" % int(sc.b2b)])
			rows.append(["All clear", "+%d" % int(sc.all_clear)])
			return {"desc": "How lines turn into attack.", "rows": rows}
		6:
			return {"desc": "Play a friend on your network. One room code, no server.",
				"rows": [["Name", app.player_name()], ["Bag", ["7-bag", "14-bag", "Random"][clampi(int(c.randomizer), 0, 2)]], ["Opponent", "Cold Clear demo"]]}
	var a: Dictionary = RiceltrisGame.about()
	var rows := [["License", a.license], ["Source", a.repository], ["Bot", "%s · %s" % [a.bot.name, a.bot.license]],
		["Built with", ", ".join(a.languages)]]
	for lib in a.libraries:
		rows.append([lib.name, lib.license])
	return {"desc": "%s v%s" % [a.name, a.version], "rows": rows}


func _fit(text: String, fs: int, family: int, weight: int, tracking: float, width: float) -> String:
	var out := text
	while out.length() > 1 and Style.text_width(out, fs, family, weight, tracking) > width:
		out = out.left(out.length() - 2).strip_edges() + "…"
	return out


func _draw_view(ci: Control, b: Button) -> void:
	var w := b.size.x
	var hx := 22.0 if fitted else 14.0
	var rects := _board_rects()
	var x0 := (rects[0] as Rect2).end.x + (40.0 if fitted else 18.0) if not rects.is_empty() else hx
	var x1 := w - hx
	var y := _boards_box().position.y + 4.0
	var bottom := b.size.y - 58.0
	if _viewing == 2:
		for i in _skins.size():
			if y + 22 > bottom:
				break
			var on := i == _skin_i
			var label := _fit(str(_skin_data[i].name).to_upper(), 14, Style.DISPLAY, 600, 0.12, x1 - x0 - 90)
			if on:
				_prect(ci, Rect2(x0, y, 4, 20), Style.YELLOW)
			_ptext(Vector2(x0 + 14, y + 15), label, 14, Style.YELLOW if on else Color("eceae4"), Style.DISPLAY, 600, 0.12)
			if str(_skins[i]) == str(app.cfg.skin):
				var tw := Style.text_width("SAVED", 10, Style.MONO, 600, 0.14) + 14
				_prect(ci, Rect2(x1 - tw, y + 1, tw, 18), Color("2c2f35"))
				_ptext(Vector2(x1 - tw + 7, y + 14), "SAVED", 10, Style.YELLOW, Style.MONO, 600, 0.14)
			y += 28
		return
	if _view.has("note"):
		for line in _wrap(str(_view.note), 12, x1 - x0):
			_ptext(Vector2(x0, y + 14), line, 12, Style.YELLOW, Style.MONO, 600, 0.04)
			y += 18
		y += 12
	for row in _view.rows:
		if y + 22 > bottom:
			break
		var k := str(row[0]).to_upper()
		_ptext(Vector2(x0, y + 14), k, 13, DIM, Style.DISPLAY, 600, 0.14)
		var kw := Style.text_width(k, 13, Style.DISPLAY, 600, 0.14) + 18
		var v := _fit(str(row[1]), 14, Style.MONO, 600, 0.0, x1 - x0 - kw)
		_ptext(Vector2(x1 - Style.text_width(v, 14, Style.MONO, 600), y + 14), v, 14, Color("eceae4"), Style.MONO, 600)
		y += 26


func _process(dt: float) -> void:
	if not is_visible_in_tree() or _ring == null:
		return
	var target := _ring_target()
	if target in _tile_nodes:
		_set_view(_tile_nodes.find(target))
	elif target != _frame:
		_set_view(-1)
	if _viewing == 2 and _skin_data.size() > 1:
		_skin_t += dt
		if _skin_t >= 1.5:
			_skin_t = 0.0
			_skin_i = (_skin_i + 1) % _skin_data.size()
			_boards[0].skin = _skin_data[_skin_i]
			_boards[0].queue_redraw()
			_bart.queue_redraw()
			_face.queue_redraw()
	var want := _aim() if fitted and not app.reduced_motion else Vector2.ZERO
	if _par.distance_to(want) > 0.0005:
		_par = _par.lerp(want, 1.0 - exp(-dt / 0.09))
		_apply_parallax()
	_follow_ring(dt)
	if _fx_t >= 0.0:
		_fx_t += dt
		if _fx_t > 0.8:
			_fx_t = -1.0
		_fx.queue_redraw()


func _aim() -> Vector2:
	var t := _ring_target()
	var c := _stage_rect(t).get_center()
	if t == _frame and _frame_ref != INF:
		c.y = _frame_ref
	return (c / STAGE - Vector2(0.5, 0.5)).clamp(Vector2(-0.5, -0.5), Vector2(0.5, 0.5))


func _apply_parallax() -> void:
	_deco.position = Vector2(_par.x * 60, _par.y * 44)
	_side.position = Vector2(_par.x * -30, _par.y * -20)
	_mid.position = Vector2(_par.x * -14, _par.y * -10)
	_hud.position = Vector2(_par.x * -8, _par.y * -6)
	_tilt(_cards)
	_tilt(_tile_nodes)
	_ftilt = Vector2(deg_to_rad(6.0 * _par.x), deg_to_rad(-4.0 * _par.y))
	_place_tilt()


func _tilt(items: Array[Button]) -> void:
	var box := Rect2(items[0].position, items[0].size)
	for b in items:
		box = box.merge(Rect2(b.position, b.size))
	var ay := deg_to_rad(14.0 * _par.x)
	var ax := deg_to_rad(-8.0 * _par.y)
	for b in items:
		var d := b.position + b.size / 2.0 - box.get_center()
		var z := -d.x * sin(ay) + d.y * sin(ax)
		b.pivot_offset = b.size / 2.0
		b.scale = Vector2.ONE * (1400.0 / (1400.0 - z))


func _ring_target() -> Control:
	var t := _nav_current()
	return t if t else _frame


func _follow_ring(dt: float) -> void:
	if not fitted:
		return
	var t := _ring_target()
	var want := _stage_rect(t).grow(22.0 if t == _frame else 9.0)
	var moved := absf(want.position.x - _ring_rect.position.x) + absf(want.position.y - _ring_rect.position.y) \
		+ absf(want.size.x - _ring_rect.size.x) + absf(want.size.y - _ring_rect.size.y)
	if moved < 0.05:
		return
	if _ring_rect.size == Vector2.ZERO or app.reduced_motion:
		_ring_rect = want
	else:
		var k := 1.0 - exp(-dt / 0.05)
		_ring_rect = Rect2(_ring_rect.position.lerp(want.position, k), _ring_rect.size.lerp(want.size, k))
	_ring.queue_redraw()


func _draw_ring() -> void:
	if not fitted or _ring_rect.size == Vector2.ZERO:
		return
	var r := _ring_rect
	for c in [r.position, Vector2(r.end.x - 24, r.position.y), Vector2(r.position.x, r.end.y - 24), r.end - Vector2(24, 24)]:
		var p: Vector2 = c
		var top := p.y == r.position.y
		var lft := p.x == r.position.x
		_ring.draw_rect(Rect2(p.x, p.y if top else p.y + 20, 24, 4), Style.YELLOW)
		_ring.draw_rect(Rect2(p.x if lft else p.x + 20, p.y, 4, 24), Style.YELLOW)


func _bezier(x1: float, y1: float, x2: float, y2: float, x: float) -> float:
	var lo := 0.0
	var hi := 1.0
	var t := x
	for _i in 24:
		t = (lo + hi) / 2.0
		var bx := 3.0 * x1 * t * (1 - t) * (1 - t) + 3.0 * x2 * t * t * (1 - t) + t * t * t
		if bx < x:
			lo = t
		else:
			hi = t
	return 3.0 * y1 * t * (1 - t) * (1 - t) + 3.0 * y2 * t * t * (1 - t) + t * t * t


func _well() -> Rect2:
	var box := _boards_box()
	var inset := 10.0 if fitted else 6.0
	return Rect2(inset, box.position.y, _frame.size.x - inset * 2.0, box.size.y)


func _draw_fx() -> void:
	if _fx_t < 0.0:
		return
	var well := _well()
	var clip := PackedVector2Array([well.position, Vector2(well.end.x, well.position.y), well.end, Vector2(well.position.x, well.end.y)])
	var s := well.size
	var widths: Array[float] = [90.0, 24.0, 8.0]
	var cols: Array[Color] = [Color(1, 0.871, 0, 0.16), Color(1, 0.871, 0, 0.45), Color(1, 1, 1, 0.5)]
	for k in 3:
		var t := (_fx_t - k * 0.06) / 0.62
		if t < 0.0 or t > 1.0:
			continue
		var e := _bezier(0.3, 0.6, 0.2, 1.0, t)
		var w := widths[k]
		var col := cols[k]
		col.a *= lerpf(1.0, 0.9, e)
		var xf := Transform2D(deg_to_rad(24), well.position + Vector2(lerpf(-0.2, 1.25, e) * s.x + w / 2.0, s.y * 0.5))
		var stripe := xf * PackedVector2Array([Vector2(-w / 2.0, -s.y * 0.9), Vector2(w / 2.0, -s.y * 0.9),
			Vector2(w / 2.0, s.y * 0.9), Vector2(-w / 2.0, s.y * 0.9)])
		for piece in Geometry2D.intersect_polygons(stripe, clip):
			_fill(_fx, piece, col)
	for k in 60:
		var c := k % 12
		var r := floori(k / 12.0)
		var t := (_fx_t - (absf(c - 5.5) * 0.035 + r * 0.02)) / 0.5
		if t <= 0.0 or t >= 1.0:
			continue
		var a := 0.0
		var sc := 1.0
		if t < 0.35:
			var u := ease(t / 0.35, -1.6)
			a = u
			sc = lerpf(0.3, 1.15, u)
		else:
			var u := ease((t - 0.35) / 0.65, -1.6)
			a = 1.0 - u
			sc = lerpf(1.15, 0.8, u)
		var centre := well.position + Vector2((0.05 + c * 0.082) * s.x + 7.5, (0.10 + r * 0.19) * s.y + 7.5)
		var col := Color(Style.YELLOW, a)
		_prect(_fx, Rect2(centre + Vector2(-0.5, -7.5) * sc, Vector2(1, 15) * sc).intersection(well), col)
		_prect(_fx, Rect2(centre + Vector2(-7.5, -0.5) * sc, Vector2(15, 1) * sc).intersection(well), col)


func _enter_view() -> void:
	if _live:
		_live.queue_free()
		_live = null
	_boards[0].skin = {}
	if _viewing == 2:
		_skin_i = maxi(0, _skins.find(str(app.cfg.skin)))
		_skin_t = 0.0
		_boards[0].skin = _skin_data[_skin_i]
	elif _viewing == 4 and not _replays.is_empty():
		_live = LiveBoard.new(app, "replay", _replays[0].text)
		_live.draw.connect(_refresh_boards)
		_bart.add_child(_live)
	_boards[0].queue_redraw()


func _view_has_board() -> bool:
	return _viewing != 7


func _view_tag() -> String:
	match _viewing:
		2:
			return str(_skin_data[_skin_i].name).to_upper() if not _skin_data.is_empty() else "SKIN"
		4:
			return "LAST REPLAY" if _live else "DEMO"
		6:
			return "COLD CLEAR"
	return app.player_name().to_upper()


func _wide_frame() -> bool:
	return _frame_width() >= 600.0
