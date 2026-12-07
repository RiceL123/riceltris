class_name InputDiagram
extends Control

const ACTION_COLORS := {
	"move_left": Color("4fd6e3"), "move_right": Color("4f8cf0"), "soft_drop": Color("62d468"),
	"hard_drop": Color("ef4f62"), "rotate_ccw": Color("f59b3d"), "rotate_cw": Color("f2d04b"),
	"rotate_180": Color("b05de0"), "hold": Color("ff7ac8"), "restart": Color("aab3c5"),
}
const ACTION_ORDER := ["move_left", "move_right", "soft_drop", "hard_drop", "rotate_ccw", "rotate_cw", "rotate_180", "hold", "restart"]
const ACTION_LABELS := {
	"move_left": "Move left", "move_right": "Move right", "soft_drop": "Soft drop",
	"hard_drop": "Hard drop", "rotate_ccw": "Rotate CCW", "rotate_cw": "Rotate CW",
	"rotate_180": "Rotate 180", "hold": "Hold", "restart": "Retry",
}

const PLATE := Color("17181b")
const PLATE_EDGE := Color("2c2f35")
const KEY := Color("24262b")
const KEY_EDGE := Color("0d0e10")
const KEY_LABEL := Color("7e818a")
const DIM := 0.28

const U := 40.0
const G := 4.0
const KB_SIZE := Vector2(18.25 * U + 28, 6.4 * U + 28)
const PAD_SIZE := Vector2(620, 330)

const F_ROW := [[0.0, KEY_ESCAPE, "Esc"], [2.0, KEY_F1, "F1"], [3.0, KEY_F2, "F2"], [4.0, KEY_F3, "F3"], [5.0, KEY_F4, "F4"],
	[6.5, KEY_F5, "F5"], [7.5, KEY_F6, "F6"], [8.5, KEY_F7, "F7"], [9.5, KEY_F8, "F8"],
	[11.0, KEY_F9, "F9"], [12.0, KEY_F10, "F10"], [13.0, KEY_F11, "F11"], [14.0, KEY_F12, "F12"]]
const ROWS := [
	[[KEY_QUOTELEFT, "`", 1.0], [KEY_1, "1", 1.0], [KEY_2, "2", 1.0], [KEY_3, "3", 1.0], [KEY_4, "4", 1.0], [KEY_5, "5", 1.0],
		[KEY_6, "6", 1.0], [KEY_7, "7", 1.0], [KEY_8, "8", 1.0], [KEY_9, "9", 1.0], [KEY_0, "0", 1.0], [KEY_MINUS, "-", 1.0],
		[KEY_EQUAL, "=", 1.0], [KEY_BACKSPACE, "Bksp", 2.0]],
	[[KEY_TAB, "Tab", 1.5], [KEY_Q, "Q", 1.0], [KEY_W, "W", 1.0], [KEY_E, "E", 1.0], [KEY_R, "R", 1.0], [KEY_T, "T", 1.0],
		[KEY_Y, "Y", 1.0], [KEY_U, "U", 1.0], [KEY_I, "I", 1.0], [KEY_O, "O", 1.0], [KEY_P, "P", 1.0], [KEY_BRACKETLEFT, "[", 1.0],
		[KEY_BRACKETRIGHT, "]", 1.0], [KEY_BACKSLASH, "\\", 1.5]],
	[[KEY_CAPSLOCK, "Caps", 1.75], [KEY_A, "A", 1.0], [KEY_S, "S", 1.0], [KEY_D, "D", 1.0], [KEY_F, "F", 1.0], [KEY_G, "G", 1.0],
		[KEY_H, "H", 1.0], [KEY_J, "J", 1.0], [KEY_K, "K", 1.0], [KEY_L, "L", 1.0], [KEY_SEMICOLON, ";", 1.0],
		[KEY_APOSTROPHE, "'", 1.0], [KEY_ENTER, "Enter", 2.25]],
	[[KEY_SHIFT, "Shift", 2.25], [KEY_Z, "Z", 1.0], [KEY_X, "X", 1.0], [KEY_C, "C", 1.0], [KEY_V, "V", 1.0], [KEY_B, "B", 1.0],
		[KEY_N, "N", 1.0], [KEY_M, "M", 1.0], [KEY_COMMA, ",", 1.0], [KEY_PERIOD, ".", 1.0], [KEY_SLASH, "/", 1.0],
		[KEY_SHIFT, "Shift", 2.75]],
	[[KEY_CTRL, "Ctrl", 1.25], [KEY_META, "Meta", 1.25], [KEY_ALT, "Alt", 1.25], [KEY_SPACE, "", 6.25],
		[KEY_ALT, "Alt", 1.25], [KEY_META, "Meta", 1.25], [KEY_MENU, "Menu", 1.25], [KEY_CTRL, "Ctrl", 1.25]],
]
const ARROWS := [[KEY_UP, "↑", 16.25, 4], [KEY_LEFT, "←", 15.25, 5], [KEY_DOWN, "↓", 16.25, 5], [KEY_RIGHT, "→", 17.25, 5]]

var pad := false
var focus_action := ""
var _scale := 1.0
var _origin := Vector2.ZERO
var _hits: Array = []


func _init(is_pad: bool) -> void:
	pad = is_pad
	size_flags_horizontal = Control.SIZE_EXPAND_FILL
	mouse_filter = Control.MOUSE_FILTER_PASS
	resized.connect(_fit)


func _fit() -> void:
	var base := PAD_SIZE if pad else KB_SIZE
	var h := floorf(size.x * base.y / base.x)
	if absf(custom_minimum_size.y - h) > 0.5:
		custom_minimum_size.y = h


func set_focus_action(action: String) -> void:
	if action != focus_action:
		focus_action = action
		queue_redraw()


func _owners(match_fn: Callable) -> Array:
	var out := []
	for action in ACTION_ORDER:
		for e in InputMap.action_get_events(action):
			if match_fn.call(e):
				out.append(action)
				break
	return out


func _key_owners(code: Key) -> Array:
	return _owners(func(e: InputEvent) -> bool:
		return e is InputEventKey and (e.physical_keycode == code or (e.physical_keycode == KEY_NONE and e.keycode == code)))


func _button_owners(b: JoyButton) -> Array:
	return _owners(func(e: InputEvent) -> bool: return e is InputEventJoypadButton and e.button_index == b)


func _axis_owners(axis: JoyAxis, sign: float) -> Array:
	return _owners(func(e: InputEvent) -> bool:
		return e is InputEventJoypadMotion and e.axis == axis and signf(e.axis_value) == sign)


func _p(v: Vector2) -> Vector2:
	return _origin + v * _scale


func _get_tooltip(at: Vector2) -> String:
	for h in _hits:
		if (h[0] as Rect2).has_point(at):
			var names: Array[String] = []
			for a in h[1]:
				names.append(ACTION_LABELS[a])
			return ", ".join(names)
	return ""


func _draw() -> void:
	var base := PAD_SIZE if pad else KB_SIZE
	_scale = minf(size.x / base.x, size.y / base.y)
	_origin = ((size - base * _scale) / 2.0).floor()
	_hits = []
	var plate := Rect2(_origin, base * _scale)
	draw_rect(plate, PLATE)
	var c := 18.0 * _scale
	draw_polyline(PackedVector2Array([plate.position, Vector2(plate.end.x - c, plate.position.y), Vector2(plate.end.x, plate.position.y + c),
		plate.end, Vector2(plate.position.x, plate.end.y), plate.position]), PLATE_EDGE, maxf(1.0, 2.0 * _scale))
	if pad:
		_draw_pad()
	else:
		_draw_keyboard()


func _alpha(acts: Array) -> float:
	return DIM if not acts.is_empty() and focus_action != "" and not acts.has(focus_action) else 1.0


func _key(pos: Vector2, w: float, h: float, acts: Array, label: String) -> void:
	var a := _alpha(acts)
	var bound := not acts.is_empty()
	var tl := _p(pos)
	var sz := Vector2(w, h) * _scale
	var lip := maxf(1.0, 3.0 * _scale)
	var fill: Color = ACTION_COLORS[acts[0]] if bound else KEY
	draw_rect(Rect2(tl + Vector2(0, lip), sz - Vector2(0, lip)), Color(0, 0, 0, 0.35 * a) if bound else KEY_EDGE)
	draw_rect(Rect2(tl, sz - Vector2(0, lip)), Color(fill, a))
	if bound:
		draw_rect(Rect2(tl, Vector2(sz.x, lip)), Color(1, 1, 1, 0.25 * a))
	var fs := maxi(6, roundi(11 * _scale))
	if label != "":
		Style.text(self, tl + Vector2(6, 15) * _scale, label, fs, Color(Style.INK if bound else KEY_LABEL, a), Style.MONO, 600)
	if bound:
		var g := 20.0 * _scale
		Icons.action(self, acts[0], Rect2(tl + Vector2(sz.x / 2.0 - g / 2.0, sz.y - lip - g - 2 * _scale), Vector2(g, g)), Color(Style.INK, a))
		_hits.append([Rect2(tl, sz), acts])


func _draw_keyboard() -> void:
	var o := Vector2(14, 14)
	for k in F_ROW:
		_key(o + Vector2(k[0] * U, 0), U - G, U - G, _key_owners(k[1]), k[2])
	for r in ROWS.size():
		var x := 0.0
		var y := (r + 1.4) * U
		for k in ROWS[r]:
			_key(o + Vector2(x * U, y), k[2] * U - G, U - G, _key_owners(k[0]), k[1])
			x += k[2]
	for k in ARROWS:
		_key(o + Vector2(k[2] * U, (k[3] + 0.4) * U), U - G, U - G, _key_owners(k[0]), k[1])


func _part(acts: Array, pts: PackedVector2Array, label: String, at: Vector2, glyph_size := 18.0) -> void:
	var a := _alpha(acts)
	var bound := not acts.is_empty()
	var scr := PackedVector2Array()
	for p in pts:
		scr.append(_p(p))
	draw_colored_polygon(scr, Color(ACTION_COLORS[acts[0]] if bound else Color("2e3137"), a))
	scr.append(scr[0])
	draw_polyline(scr, Color(KEY_EDGE if bound else Color("44474f"), a), maxf(1.0, 1.5 * _scale))
	var c := _p(at)
	if bound:
		var g := glyph_size * _scale
		Icons.action(self, acts[0], Rect2(c - Vector2(g, g) / 2.0, Vector2(g, g)), Color(Style.INK, a))
		var bb := Rect2(scr[0], Vector2.ZERO)
		for p in scr:
			bb = bb.expand(p)
		_hits.append([bb, acts])
	elif label != "":
		var fs := maxi(6, roundi(12 * _scale))
		Style.text(self, Vector2(c.x - 40 * _scale, c.y + Style.baseline(fs, Style.MONO, 700)), label, fs, KEY_LABEL,
			Style.MONO, 700, 0.0, HORIZONTAL_ALIGNMENT_CENTER, 80 * _scale)


func _poly(pts: Array) -> PackedVector2Array:
	var out := PackedVector2Array()
	for p in pts:
		out.append(Vector2(p[0], p[1]))
	return out


func _diamond(c: Vector2, r: float) -> PackedVector2Array:
	return PackedVector2Array([c + Vector2(0, -r), c + Vector2(r, 0), c + Vector2(0, r), c + Vector2(-r, 0)])


func _oct(c: Vector2, r: float) -> PackedVector2Array:
	var k := r * 0.41
	return PackedVector2Array([c + Vector2(-k, -r), c + Vector2(k, -r), c + Vector2(r, -k), c + Vector2(r, k),
		c + Vector2(k, r), c + Vector2(-k, r), c + Vector2(-r, k), c + Vector2(-r, -k)])


func _stick(c: Vector2, r: float, ax: JoyAxis, ay: JoyAxis, press: JoyButton, label: String) -> void:
	var w := r * 0.54
	var n := r * 1.3
	var tip := r * 1.77
	_part(_axis_owners(ay, -1.0), _poly([[c.x - w, c.y - n], [c.x + w, c.y - n], [c.x, c.y - tip]]), "", c + Vector2(0, -n - 4), 12)
	_part(_axis_owners(ay, 1.0), _poly([[c.x - w, c.y + n], [c.x + w, c.y + n], [c.x, c.y + tip]]), "", c + Vector2(0, n + 4), 12)
	_part(_axis_owners(ax, -1.0), _poly([[c.x - n, c.y - w], [c.x - n, c.y + w], [c.x - tip, c.y]]), "", c + Vector2(-n - 4, 0), 12)
	_part(_axis_owners(ax, 1.0), _poly([[c.x + n, c.y - w], [c.x + n, c.y + w], [c.x + tip, c.y]]), "", c + Vector2(n + 4, 0), 12)
	_part(_button_owners(press), _oct(c, r), label, c)


func _draw_pad() -> void:
	var body := _poly([[150, 92], [250, 80], [370, 80], [470, 92], [540, 132], [585, 262], [560, 300], [500, 300], [440, 240],
		[180, 240], [120, 300], [60, 300], [35, 262], [80, 132]])
	var scr := PackedVector2Array()
	for p in body:
		scr.append(_p(p))
	draw_colored_polygon(scr, Color("202226"))
	scr.append(scr[0])
	draw_polyline(scr, Style.INK_LINE, maxf(1.0, 2.0 * _scale))
	var bridge := PackedVector2Array()
	for p in _poly([[250, 80], [370, 80], [380, 100], [240, 100]]):
		bridge.append(_p(p))
	draw_colored_polygon(bridge, Style.INK_3)

	_part(_axis_owners(JOY_AXIS_TRIGGER_LEFT, 1.0), _poly([[150, 44], [232, 36], [236, 62], [150, 70]]), "LT", Vector2(192, 54))
	_part(_axis_owners(JOY_AXIS_TRIGGER_RIGHT, 1.0), _poly([[470, 44], [388, 36], [384, 62], [470, 70]]), "RT", Vector2(428, 54))
	_part(_button_owners(JOY_BUTTON_LEFT_SHOULDER), _poly([[136, 76], [240, 66], [244, 82], [150, 94]]), "LB", Vector2(192, 80), 14)
	_part(_button_owners(JOY_BUTTON_RIGHT_SHOULDER), _poly([[484, 76], [380, 66], [376, 82], [470, 94]]), "RB", Vector2(428, 80), 14)

	_stick(Vector2(160, 150), 26, JOY_AXIS_LEFT_X, JOY_AXIS_LEFT_Y, JOY_BUTTON_LEFT_STICK, "LS")

	var d := Vector2(240, 220)
	var a := 15.0
	var l := 38.0
	_part(_button_owners(JOY_BUTTON_DPAD_UP), _poly([[d.x - a, d.y - a], [d.x - a, d.y - l], [d.x + a, d.y - l], [d.x + a, d.y - a], [d.x, d.y - 4]]), "↑", d + Vector2(0, -26))
	_part(_button_owners(JOY_BUTTON_DPAD_DOWN), _poly([[d.x + a, d.y + a], [d.x + a, d.y + l], [d.x - a, d.y + l], [d.x - a, d.y + a], [d.x, d.y + 4]]), "↓", d + Vector2(0, 26))
	_part(_button_owners(JOY_BUTTON_DPAD_LEFT), _poly([[d.x - a, d.y + a], [d.x - l, d.y + a], [d.x - l, d.y - a], [d.x - a, d.y - a], [d.x - 4, d.y]]), "←", d + Vector2(-26, 0))
	_part(_button_owners(JOY_BUTTON_DPAD_RIGHT), _poly([[d.x + a, d.y - a], [d.x + l, d.y - a], [d.x + l, d.y + a], [d.x + a, d.y + a], [d.x + 4, d.y]]), "→", d + Vector2(26, 0))

	var f := Vector2(460, 150)
	var s := 32.0
	_part(_button_owners(JOY_BUTTON_Y), _diamond(f + Vector2(0, -s), 17), "Y", f + Vector2(0, -s), 16)
	_part(_button_owners(JOY_BUTTON_X), _diamond(f + Vector2(-s, 0), 17), "X", f + Vector2(-s, 0), 16)
	_part(_button_owners(JOY_BUTTON_B), _diamond(f + Vector2(s, 0), 17), "B", f + Vector2(s, 0), 16)
	_part(_button_owners(JOY_BUTTON_A), _diamond(f + Vector2(0, s), 17), "A", f + Vector2(0, s), 16)

	_stick(Vector2(380, 220), 22, JOY_AXIS_RIGHT_X, JOY_AXIS_RIGHT_Y, JOY_BUTTON_RIGHT_STICK, "RS")

	_part(_button_owners(JOY_BUTTON_BACK), _poly([[268, 136], [298, 136], [298, 150], [268, 150]]), "", Vector2(283, 143), 12)
	_part(_button_owners(JOY_BUTTON_START), _poly([[322, 136], [352, 136], [352, 150], [322, 150]]), "", Vector2(337, 143), 12)
	var fs := maxi(6, roundi(9 * _scale))
	for t in [["BACK", 283.0], ["START", 337.0]]:
		Style.text(self, _p(Vector2(t[1] - 30, 168)), t[0], fs, KEY_LABEL, Style.MONO, 500, 0.0, HORIZONTAL_ALIGNMENT_CENTER, 60 * _scale)
