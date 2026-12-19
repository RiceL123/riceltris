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
const PAD_MARGIN := 150.0
const PAD_SIZE := Vector2(620 + 2 * PAD_MARGIN, 340)
const TAG_W := 118.0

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
var _off := Vector2.ZERO
var _anchors: Array = []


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
	return _origin + (v + _off) * _scale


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
	# Solid beneath, so a dimmed part does not show what it lies over.
	draw_colored_polygon(scr, PLATE)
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
		_anchors.append([at, acts])
	elif label != "":
		var fs := maxi(6, roundi(12 * _scale))
		Style.text(self, Vector2(c.x - 40 * _scale, c.y + Style.baseline(fs, Style.MONO, 700)), label, fs, KEY_LABEL,
			Style.MONO, 700, 0.0, HORIZONTAL_ALIGNMENT_CENTER, 80 * _scale)


func _poly(pts: Array) -> PackedVector2Array:
	var out := PackedVector2Array()
	for p in pts:
		out.append(Vector2(p[0], p[1]))
	return out


# The pad is drawn in curves, as one is held, from the same shapes as the web's (site/src/devices.js), in the 620 by
# 340 it is drawn in.
func _cubic(from: Vector2, c1: Vector2, c2: Vector2, to: Vector2, steps := 14) -> PackedVector2Array:
	var out := PackedVector2Array()
	for i in range(1, steps + 1):
		var t := float(i) / steps
		var u := 1.0 - t
		out.append(u * u * u * from + 3 * u * u * t * c1 + 3 * u * t * t * c2 + t * t * t * to)
	return out


func _curve(start: Vector2, segments: Array) -> PackedVector2Array:
	var out := PackedVector2Array([start])
	for seg in segments:
		out.append_array(_cubic(out[out.size() - 1], seg[0], seg[1], seg[2]))
	return out


func _mirror(pts: PackedVector2Array) -> PackedVector2Array:
	var out := PackedVector2Array()
	for i in range(pts.size() - 1, -1, -1):
		out.append(Vector2(620 - pts[i].x, pts[i].y))
	return out


## A polygon with each corner rounded off by its radius in `radii`, or by `radii` itself when it is a number.
func _rounded(pts: PackedVector2Array, radii: Variant) -> PackedVector2Array:
	var out := PackedVector2Array()
	var n := pts.size()
	for i in n:
		var p := pts[i]
		var r: float = radii[i] if radii is Array else radii
		var cut := func(q: Vector2) -> Vector2:
			var d := maxf(p.distance_to(q), 0.001)
			return p + (q - p) * (minf(r, d / 2.0) / d)
		var a: Vector2 = cut.call(pts[(i + n - 1) % n])
		var b: Vector2 = cut.call(pts[(i + 1) % n])
		for k in 7:
			var t := k / 6.0
			out.append((1 - t) * (1 - t) * a + 2 * (1 - t) * t * p + t * t * b)
	return out


func _circle(c: Vector2, r: float) -> PackedVector2Array:
	var out := PackedVector2Array()
	var steps := maxi(16, ceili(r * 1.2))
	for i in steps:
		out.append(c + Vector2.from_angle(TAU * i / steps) * r)
	return out


## Half the body, from the middle of its top edge round the left grip to the middle of its bottom edge: the outline of a
## modern pad seen from the front, its top edge almost level to round shoulders, its sides falling nearly straight to
## full round grips, and between the grips a level edge a little under the D-pad and the right stick.
func _pad_half() -> PackedVector2Array:
	return _curve(Vector2(310, 70), [
		[Vector2(260, 70), Vector2(205, 62), Vector2(168, 63)],
		[Vector2(138, 64), Vector2(120, 80), Vector2(113, 104)],
		[Vector2(104, 135), Vector2(96, 190), Vector2(96, 236)],
		[Vector2(96, 290), Vector2(112, 336), Vector2(140, 335)],
		[Vector2(164, 334), Vector2(180, 314), Vector2(196, 290)],
		[Vector2(211, 267), Vector2(250, 262), Vector2(310, 262)],
	])


## A band wrapping the outline from point `from` to point `to`, standing out of it by up to `width` and tapering round at
## both ends: the bumper over a shoulder. It reaches a little inside the outline, where the body covers it.
func _band(pts: PackedVector2Array, from: int, to: int, width: float) -> PackedVector2Array:
	var outer := PackedVector2Array()
	var inner := PackedVector2Array()
	for i in range(from, to + 1):
		var t := pts[mini(i + 1, pts.size() - 1)] - pts[maxi(i - 1, 0)]
		var n := Vector2(-t.y, t.x).normalized()
		var out := width * sqrt(sin(PI * (i - from) / float(to - from)))
		outer.append(pts[i] + n * out)
		inner.append(pts[i] - n * 8.0)
	inner.reverse()
	outer.append_array(inner)
	return outer


func _stick(c: Vector2, r: float, ax: JoyAxis, ay: JoyAxis, press: JoyButton, label: String) -> void:
	var w := r * 0.54
	var n := r * 1.3
	var tip := r * 1.77
	_part(_axis_owners(ay, -1.0), _rounded(_poly([[c.x - w, c.y - n], [c.x + w, c.y - n], [c.x, c.y - tip]]), 2.5), "", c + Vector2(0, -n - 5), 12)
	_part(_axis_owners(ay, 1.0), _rounded(_poly([[c.x - w, c.y + n], [c.x + w, c.y + n], [c.x, c.y + tip]]), 2.5), "", c + Vector2(0, n + 5), 12)
	_part(_axis_owners(ax, -1.0), _rounded(_poly([[c.x - n, c.y - w], [c.x - n, c.y + w], [c.x - tip, c.y]]), 2.5), "", c + Vector2(-n - 5, 0), 12)
	_part(_axis_owners(ax, 1.0), _rounded(_poly([[c.x + n, c.y - w], [c.x + n, c.y + w], [c.x + tip, c.y]]), 2.5), "", c + Vector2(n + 5, 0), 12)
	_part(_button_owners(press), _circle(c, r), label, c)
	# The cap's dished top: a ring inside its rim.
	draw_arc(_p(c), r * 0.74 * _scale, 0, TAU, 48, Color(0, 0, 0, 0.3), maxf(1.0, 1.5 * _scale), true)


func _draw_pad() -> void:
	_anchors = []
	_off = Vector2(PAD_MARGIN, 0)
	# Where the parts sit is taken from photographs of a modern pad: the left stick high on the left and the face
	# buttons level with it on the right, the D-pad and the right stick lower and closer in.
	var half := _pad_half()
	var trigger := _curve(Vector2(142, 74), [[Vector2(142, 50), Vector2(148, 30), Vector2(174, 26)],
		[Vector2(198, 22), Vector2(222, 22), Vector2(236, 30)], [Vector2(248, 38), Vector2(250, 56), Vector2(250, 74)]])
	var bumper := _band(half, 5, 30, 17)
	_part(_axis_owners(JOY_AXIS_TRIGGER_LEFT, 1.0), trigger, "LT", Vector2(196, 40))
	_part(_axis_owners(JOY_AXIS_TRIGGER_RIGHT, 1.0), _mirror(trigger), "RT", Vector2(424, 40))
	_part(_button_owners(JOY_BUTTON_LEFT_SHOULDER), bumper, "LB", Vector2(156, 57), 14)
	_part(_button_owners(JOY_BUTTON_RIGHT_SHOULDER), _mirror(bumper), "RB", Vector2(464, 57), 14)

	var body := PackedVector2Array(half)
	var other := _mirror(half)
	body.append_array(other.slice(1, other.size() - 1))
	_shape(body, Color("202226"), Color("3a3d45"), 2.0)
	_shape(_circle(Vector2(310, 94), 13), Color("2a2d33"), Color("3a3d45"), 1.5)

	_well(Vector2(187, 134), 44)
	_stick(Vector2(187, 134), 22, JOY_AXIS_LEFT_X, JOY_AXIS_LEFT_Y, JOY_BUTTON_LEFT_STICK, "LS")

	var d := Vector2(243, 204)
	var a := 13.0
	var l := 34.0
	var arm := [1.0, 7.0, 7.0, 1.0, 1.0]
	_well(d, 40)
	_part(_button_owners(JOY_BUTTON_DPAD_UP), _rounded(_poly([[d.x - a, d.y - a], [d.x - a, d.y - l], [d.x + a, d.y - l], [d.x + a, d.y - a], [d.x, d.y - 4]]), arm), "↑", d + Vector2(0, -23))
	_part(_button_owners(JOY_BUTTON_DPAD_DOWN), _rounded(_poly([[d.x - a, d.y + a], [d.x - a, d.y + l], [d.x + a, d.y + l], [d.x + a, d.y + a], [d.x, d.y + 4]]), arm), "↓", d + Vector2(0, 23))
	_part(_button_owners(JOY_BUTTON_DPAD_LEFT), _rounded(_poly([[d.x - a, d.y - a], [d.x - l, d.y - a], [d.x - l, d.y + a], [d.x - a, d.y + a], [d.x - 4, d.y]]), arm), "←", d + Vector2(-23, 0))
	_part(_button_owners(JOY_BUTTON_DPAD_RIGHT), _rounded(_poly([[d.x + a, d.y - a], [d.x + l, d.y - a], [d.x + l, d.y + a], [d.x + a, d.y + a], [d.x + 4, d.y]]), arm), "→", d + Vector2(23, 0))

	var f := Vector2(433, 134)
	var s := 31.0
	_part(_button_owners(JOY_BUTTON_Y), _circle(f + Vector2(0, -s), 16), "Y", f + Vector2(0, -s))
	_part(_button_owners(JOY_BUTTON_X), _circle(f + Vector2(-s, 0), 16), "X", f + Vector2(-s, 0))
	_part(_button_owners(JOY_BUTTON_B), _circle(f + Vector2(s, 0), 16), "B", f + Vector2(s, 0))
	_part(_button_owners(JOY_BUTTON_A), _circle(f + Vector2(0, s), 16), "A", f + Vector2(0, s))

	_well(Vector2(377, 204), 44)
	_stick(Vector2(377, 204), 22, JOY_AXIS_RIGHT_X, JOY_AXIS_RIGHT_Y, JOY_BUTTON_RIGHT_STICK, "RS")

	_part(_button_owners(JOY_BUTTON_BACK), _circle(Vector2(268, 134), 10), "", Vector2(268, 134), 12)
	_part(_button_owners(JOY_BUTTON_START), _circle(Vector2(352, 134), 10), "", Vector2(352, 134), 12)
	var fs := maxi(6, roundi(10 * _scale))
	for t in [["BACK", 268.0], ["START", 352.0]]:
		Style.text(self, _p(Vector2(t[1] - 30, 162)), t[0], fs, KEY_LABEL, Style.MONO, 500, 0.0, HORIZONTAL_ALIGNMENT_CENTER, 60 * _scale)
	_off = Vector2.ZERO
	_leaders()


func _shape(pts: PackedVector2Array, fill: Color, edge: Color, width: float) -> void:
	var scr := _screen(pts)
	draw_colored_polygon(scr, fill)
	scr.append(scr[0])
	draw_polyline(scr, edge, maxf(1.0, width * _scale), true)


func _screen(pts: PackedVector2Array) -> PackedVector2Array:
	var out := PackedVector2Array()
	for p in pts:
		out.append(_p(p))
	return out


func _well(c: Vector2, r: float) -> void:
	_shape(_circle(c, r), Color("17181b"), Color("33363d"), 1.5)


func _leaders() -> void:
	var left: Array = []
	var right: Array = []
	for an in _anchors:
		(left if (an[0] as Vector2).x < 310 else right).append(an)
	for side in 2:
		var list: Array = right if side == 1 else left
		list.sort_custom(func(p: Array, q: Array) -> bool: return p[0].y < q[0].y)
		var gap := 30.0
		var y := 24.0 - gap
		var ys: Array[float] = []
		for an in list:
			y = maxf(an[0].y, y + gap)
			ys.append(y)
		var floor_y := PAD_SIZE.y - 24
		for i in range(ys.size() - 1, -1, -1):
			ys[i] = minf(ys[i], floor_y)
			floor_y -= gap
		for i in list.size():
			var an: Array = list[i]
			var acts: Array = an[1]
			var alpha := _alpha(acts)
			var color := Color(ACTION_COLORS[acts[0]], alpha)
			var ty := ys[i]
			var p := Vector2(PAD_MARGIN + an[0].x, an[0].y)
			var edge := PAD_SIZE.x - 12 if side == 1 else 12.0
			var elbow := PAD_SIZE.x - PAD_MARGIN + 4 if side == 1 else PAD_MARGIN - 4.0
			var dir := (Vector2(elbow, ty) - p).normalized()
			var e := p + dir * 20.0
			var end_x := edge - TAG_W if side == 1 else edge + TAG_W
			draw_polyline(PackedVector2Array([_p(e), _p(Vector2(elbow, ty)), _p(Vector2(end_x, ty))]), color, maxf(1.0, 1.5 * _scale))
			draw_rect(Rect2(_p(e - Vector2(2.5, 2.5)), Vector2(5, 5) * _scale), color)
			var tx := edge - TAG_W if side == 1 else edge
			var tag := Rect2(_p(Vector2(tx, ty - 11)), Vector2(TAG_W, 22) * _scale)
			draw_rect(tag, color)
			var names: Array[String] = []
			for act in acts:
				names.append(str(ACTION_LABELS[act]).to_upper())
			var text := " / ".join(names)
			var fs := maxi(6, roundi(14 * _scale))
			while fs > 6 and Style.text_width(text, fs, Style.DISPLAY, 700, 0.06) > (TAG_W - 12) * _scale:
				fs -= 1
			Style.text(self, Vector2(tag.position.x + 8 * _scale, tag.get_center().y + Style.baseline(fs, Style.DISPLAY, 700)), text, fs,
				Color(Style.INK, alpha), Style.DISPLAY, 700, 0.06)
