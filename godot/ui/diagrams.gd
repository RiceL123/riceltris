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


## A part the player can press, lit in the colour of what it does, with that action's glyph on it, or else its own
## name. `opts` may hold: `size`, the name's size; `r`, how far from its middle a line to it starts; `glyph`, false to
## leave the glyph off; `around`, the middle and radius of the group the part is in (a stick, the D-pad, the face
## buttons) or that stands between it and its name, for a line from its far side to go round rather than across; and
## `over`, for that line to go over the top of it.
func _part(acts: Array, pts: PackedVector2Array, label: String, at: Vector2, opts := {}) -> void:
	var size: float = opts.get("size", 14.0)
	var a := _alpha(acts)
	var bound := not acts.is_empty()
	var scr := _screen(pts)
	# Solid beneath, so a dimmed part does not show what it lies over.
	draw_colored_polygon(scr, PLATE)
	draw_colored_polygon(scr, Color(ACTION_COLORS[acts[0]] if bound else Color("2e3137"), a))
	scr.append(scr[0])
	draw_polyline(scr, Color(KEY_EDGE if bound else Color("4a4d56"), a), maxf(1.0, 1.5 * _scale), true)
	var c := _p(at)
	if bound:
		if opts.get("glyph", true):
			var g := size * 1.3 * _scale
			Icons.action(self, acts[0], Rect2(c - Vector2(g, g) / 2.0, Vector2(g, g)), Color(Style.INK, a))
		var bb := Rect2(scr[0], Vector2.ZERO)
		for p in scr:
			bb = bb.expand(p)
		_hits.append([bb, acts])
		var around: Variant = opts.get("around")
		var key: float = at.y
		if opts.get("over", false):
			key = around.y - around.z
		_anchors.append({"at": at, "acts": acts, "r": opts.get("r", 14.0), "around": around, "key": key})
	elif label != "":
		var fs := maxi(6, roundi(size * _scale))
		Style.text(self, Vector2(c.x - 40 * _scale, c.y + Style.baseline(fs, Style.MONO, 700)), label, fs, KEY_LABEL,
			Style.MONO, 700, 0.0, HORIZONTAL_ALIGNMENT_CENTER, 80 * _scale)


func _poly(pts: Array) -> PackedVector2Array:
	var out := PackedVector2Array()
	for p in pts:
		out.append(Vector2(p[0], p[1]))
	return out


# The pad, in the 620 by 340 it is drawn in, from curves: from the same shapes as the web's (site/src/devices.js), so
# the two look the same.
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


func _arc(c: Vector2, r: float, from: float, to: float, steps := 12) -> PackedVector2Array:
	var out := PackedVector2Array()
	for i in steps + 1:
		out.append(c + Vector2.from_angle(from + (to - from) * i / steps) * r)
	return out


## Half the body, from the middle of its top edge round the left grip to the middle of its bottom edge, as a modern pad
## is seen from the front: a wide top edge dipping a little at the middle, round shoulders, sides falling and splaying
## a little outward into full round grips, and between the grips a bottom edge arched up under the D-pad and the right
## stick.
func _pad_half() -> PackedVector2Array:
	return _curve(Vector2(310, 73), [
		[Vector2(270, 73), Vector2(236, 65), Vector2(199, 65)],
		[Vector2(160, 65), Vector2(134, 80), Vector2(126, 110)],
		[Vector2(118, 140), Vector2(112, 190), Vector2(114, 240)],
		[Vector2(116, 300), Vector2(140, 334), Vector2(172, 332)],
		[Vector2(200, 330), Vector2(218, 302), Vector2(234, 284)],
		[Vector2(252, 266), Vector2(280, 262), Vector2(310, 262)],
	])


## A bar lying along the outline from point `from` to point `to`, between `inner` and `outer` off it, with round ends:
## the bumper over a shoulder.
func _band(pts: PackedVector2Array, from: int, to: int, inner: float, outer: float) -> PackedVector2Array:
	var outs := PackedVector2Array()
	var ins := PackedVector2Array()
	var dirs := PackedVector2Array()
	for i in range(from, to + 1):
		var t := (pts[i + 1] - pts[i - 1]).normalized()
		var n := Vector2(t.y, -t.x)
		dirs.append(t)
		outs.append(pts[i] + n * outer)
		ins.append(pts[i] + n * inner)
	# A half circle from `p` to `q` bulging along `t`.
	var cap := func(p: Vector2, q: Vector2, t: Vector2) -> PackedVector2Array:
		var c := (p + q) / 2.0
		var h := (p - q) / 2.0
		var out := PackedVector2Array()
		for i in 7:
			var s := PI * (i + 1) / 8.0
			out.append(c + h * cos(s) + t * h.length() * sin(s))
		return out
	var last := dirs.size() - 1
	var out := PackedVector2Array(outs)
	out.append_array(cap.call(outs[last], ins[last], dirs[last]))
	for i in range(last, -1, -1):
		out.append(ins[i])
	out.append_array(cap.call(ins[0], outs[0], -dirs[0]))
	return out


## A stick: its cap in a round well, and round the cap four arcs, one for each way it is pushed.
func _stick(c: Vector2, ax: JoyAxis, ay: JoyAxis, press: JoyButton, label: String) -> void:
	_well(c, 34)
	for d in [[ay, -1.0, -PI / 2], [ay, 1.0, PI / 2], [ax, -1.0, PI], [ax, 1.0, 0.0]]:
		var mid: float = d[2]
		var sector := _arc(c, 31, mid - 0.6, mid + 0.6)
		sector.append_array(_arc(c, 23, mid + 0.6, mid - 0.6))
		_part(_axis_owners(d[0], d[1]), sector, "", c + Vector2.from_angle(mid) * 27,
			{"r": 7.0, "glyph": false, "around": Vector3(c.x, c.y, 38)})
	_part(_button_owners(press), _circle(c, 19.5), label, c, {"size": 12.0, "r": 19.0})
	# The cap's dished top: a ring inside its rim.
	draw_arc(_p(c), 14 * _scale, 0, TAU, 48, Color(0, 0, 0, 0.3), maxf(1.0, 1.5 * _scale), true)


func _draw_pad() -> void:
	_anchors = []
	_off = Vector2(PAD_MARGIN, 0)
	var half := _pad_half()
	var trigger := _curve(Vector2(140, 92), [[Vector2(134, 60), Vector2(156, 30), Vector2(194, 28)],
		[Vector2(226, 26), Vector2(250, 36), Vector2(256, 56)], [Vector2(259, 66), Vector2(259, 80), Vector2(258, 92)]])
	var bumper := _band(half, 5, 25, -1, 15)
	var seam := _curve(half[36], [[Vector2(160, 188), Vector2(212, 232), half[68]]])

	# Where the parts sit is measured from photographs of a modern pad: the left stick high on the left and the face
	# buttons level with it on the right, the D-pad and the right stick lower and closer in, the guide button high in
	# the middle with the view and menu buttons either side under it.
	_part(_axis_owners(JOY_AXIS_TRIGGER_LEFT, 1.0), trigger, "LT", Vector2(196, 41), {"size": 12.0, "r": 12.0})
	_part(_axis_owners(JOY_AXIS_TRIGGER_RIGHT, 1.0), _mirror(trigger), "RT", Vector2(424, 41), {"size": 12.0, "r": 12.0})
	var body := PackedVector2Array(half)
	var other := _mirror(half)
	body.append_array(other.slice(1, other.size() - 1))
	_shape(body, Color("202226"), Color("3e414a"), 2.0)
	# The grips, a shade darker below where they meet the face.
	var grip := PackedVector2Array(seam)
	for i in range(67, 36, -1):
		grip.append(half[i])
	draw_colored_polygon(_screen(grip), Color("1c1e22"))
	draw_colored_polygon(_screen(_mirror(grip)), Color("1c1e22"))
	draw_polyline(_screen(seam), Color("2f3238"), maxf(1.0, 1.5 * _scale), true)
	draw_polyline(_screen(_mirror(seam)), Color("2f3238"), maxf(1.0, 1.5 * _scale), true)
	_part(_button_owners(JOY_BUTTON_LEFT_SHOULDER), bumper, "LB", Vector2(186, 57), {"size": 10.0, "r": 8.0, "glyph": false})
	_part(_button_owners(JOY_BUTTON_RIGHT_SHOULDER), _mirror(bumper), "RB", Vector2(434, 57), {"size": 10.0, "r": 8.0, "glyph": false})

	_stick(Vector2(212, 133), JOY_AXIS_LEFT_X, JOY_AXIS_LEFT_Y, JOY_BUTTON_LEFT_STICK, "LS")
	_stick(Vector2(359, 199), JOY_AXIS_RIGHT_X, JOY_AXIS_RIGHT_Y, JOY_BUTTON_RIGHT_STICK, "RS")

	# The D-pad: a cross of four arms meeting under a round middle, in a well.
	var d := Vector2(261, 199)
	var w := 10.0
	var l := 28.0
	var arm := [0.0, 5.0, 5.0, 0.0, 0.0]
	var dpad := {"size": 12.0, "around": Vector3(d.x, d.y, 38)}
	_well(d, 34)
	_part(_button_owners(JOY_BUTTON_DPAD_UP), _rounded(_poly([[d.x - w, d.y - w], [d.x - w, d.y - l], [d.x + w, d.y - l], [d.x + w, d.y - w], [d.x, d.y]]), arm), "", d + Vector2(0, -18), dpad)
	_part(_button_owners(JOY_BUTTON_DPAD_DOWN), _rounded(_poly([[d.x + w, d.y + w], [d.x + w, d.y + l], [d.x - w, d.y + l], [d.x - w, d.y + w], [d.x, d.y]]), arm), "", d + Vector2(0, 18), dpad)
	_part(_button_owners(JOY_BUTTON_DPAD_LEFT), _rounded(_poly([[d.x - w, d.y + w], [d.x - l, d.y + w], [d.x - l, d.y - w], [d.x - w, d.y - w], [d.x, d.y]]), arm), "", d + Vector2(-18, 0), dpad)
	_part(_button_owners(JOY_BUTTON_DPAD_RIGHT), _rounded(_poly([[d.x + w, d.y - w], [d.x + l, d.y - w], [d.x + l, d.y + w], [d.x + w, d.y + w], [d.x, d.y]]), arm), "", d + Vector2(18, 0), dpad)
	_shape(_circle(d, 7), Color("26282d"), Color("4a4d56"), 1.5)

	# The face buttons, a diamond: Y at the top, B right, A at the bottom and X left.
	var f := Vector2(406, 134)
	var s := 26.0
	var face := {"size": 12.0, "r": 13.0, "around": Vector3(f.x, f.y, s + 17)}
	_part(_button_owners(JOY_BUTTON_Y), _circle(f + Vector2(0, -s), 13), "Y", f + Vector2(0, -s), face)
	_part(_button_owners(JOY_BUTTON_X), _circle(f + Vector2(-s, 0), 13), "X", f + Vector2(-s, 0), face)
	_part(_button_owners(JOY_BUTTON_B), _circle(f + Vector2(s, 0), 13), "B", f + Vector2(s, 0), face)
	_part(_button_owners(JOY_BUTTON_A), _circle(f + Vector2(0, s), 13), "A", f + Vector2(0, s), face)

	# The guide button, and the view and menu buttons, each marked as on the pad when nothing is set to it.
	_shape(_circle(Vector2(310, 95), 14), Color("2a2d33"), Color("4a4d56"), 1.5)
	draw_arc(_p(Vector2(310, 95)), 9 * _scale, 0, TAU, 40, Color("3e414a"), maxf(1.0, 1.5 * _scale), true)
	var view := _button_owners(JOY_BUTTON_BACK)
	var menu := _button_owners(JOY_BUTTON_START)
	_part(view, _circle(Vector2(278, 133), 8), "", Vector2(278, 133), {"size": 11.0, "r": 8.0, "around": Vector3(212, 133, 45), "over": true})
	_part(menu, _circle(Vector2(342, 133), 8), "", Vector2(342, 133), {"size": 11.0, "r": 8.0, "around": Vector3(406, 134, 47), "over": true})
	var thin := maxf(1.0, 1.1 * _scale)
	if view.is_empty():
		draw_rect(Rect2(_p(Vector2(273.5, 129)), Vector2(6, 5) * _scale), KEY_LABEL, false, thin)
		draw_rect(Rect2(_p(Vector2(276.5, 132)), Vector2(6, 5) * _scale), Color("2e3137"))
		draw_rect(Rect2(_p(Vector2(276.5, 132)), Vector2(6, 5) * _scale), KEY_LABEL, false, thin)
	if menu.is_empty():
		for y in [130.5, 133.0, 135.5]:
			draw_line(_p(Vector2(338.5, y)), _p(Vector2(345.5, y)), KEY_LABEL, thin)
	_shape(_rounded(_poly([[303, 148], [317, 148], [317, 155], [303, 155]]), 3.5), Color("2a2d33"), Color("4a4d56"), 1.2)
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


## The line's way from its part to the bend at `elbow`, `ty`: straight out, or from a part on the far side of its group
## round the group's edge until it can run straight.
func _route(an: Dictionary, elbow: float, ty: float) -> PackedVector2Array:
	var p: Vector2 = an.at
	var r: float = an.r
	var around: Variant = an.around
	if around != null and (p.x - around.x) * (elbow - around.x) < 0:
		var c := Vector2(around.x, around.y)
		var rr: float = around.z
		var t0 := atan2(p.y - c.y, p.x - c.x)
		var way := signf(sin((PI / 2 if ty > c.y - 4 else -PI / 2) - t0))
		if way == 0:
			way = 1.0
		var to := Vector2(elbow, ty) - c
		var phi := to.angle()
		var al := acos(minf(1.0, rr / to.length()))
		var turn := INF
		for t in [phi + al, phi - al]:
			turn = minf(turn, fposmod(way * (t - t0), TAU))
		var bend := _arc(c, rr, t0, t0 + way * turn, maxi(2, ceili(turn * 8)))
		# From a part outside the group, first straight to it.
		if p.distance_to(c) - rr > r:
			bend.insert(0, p - Vector2.from_angle(t0) * (r + 4))
		return bend
	var dir := (Vector2(elbow, ty) - p).normalized()
	return PackedVector2Array([p + dir * (r + 4)])


## The lines out to the names, in a column down each side. Each starts at its part and runs straight to a bend at the
## column's edge; where two would cross, the two names swap places.
func _leaders() -> void:
	var left: Array = []
	var right: Array = []
	for an in _anchors:
		(left if (an.at as Vector2).x < 310 else right).append(an)
	for side in 2:
		var list: Array = right if side == 1 else left
		var elbow := 624.0 if side == 1 else -4.0
		list.sort_custom(func(p: Dictionary, q: Dictionary) -> bool:
			if p.key != q.key:
				return p.key < q.key
			return p.at.x > q.at.x if side == 1 else p.at.x < q.at.x)
		var ys := _slots(list)
		var swapped := true
		var pass_ := 0
		while swapped and pass_ < 40:
			swapped = false
			pass_ += 1
			for i in list.size():
				for j in range(i + 1, list.size()):
					var a: Vector2 = _route(list[i], elbow, ys[i])[-1]
					var b: Vector2 = _route(list[j], elbow, ys[j])[-1]
					if Geometry2D.segment_intersects_segment(a, Vector2(elbow, ys[i]), b, Vector2(elbow, ys[j])) == null:
						continue
					var keep: Dictionary = list[i]
					list[i] = list[j]
					list[j] = keep
					ys = _slots(list)
					swapped = true
		for i in list.size():
			var an: Dictionary = list[i]
			var acts: Array = an.acts
			var alpha := _alpha(acts)
			var color := Color(ACTION_COLORS[acts[0]], alpha)
			var ty := ys[i]
			var edge := PAD_SIZE.x - 12 if side == 1 else 12.0
			var line := PackedVector2Array()
			for q in _route(an, elbow, ty):
				line.append(_p(q + Vector2(PAD_MARGIN, 0)))
			var start := line[0]
			line.append(_p(Vector2(PAD_MARGIN + elbow, ty)))
			line.append(_p(Vector2(edge - TAG_W if side == 1 else edge + TAG_W, ty)))
			# Dark beneath, so a line reads where it runs over the pad.
			draw_polyline(line, Color(PLATE, alpha), maxf(2.0, 4.0 * _scale), true)
			draw_polyline(line, color, maxf(1.0, 1.5 * _scale), true)
			draw_circle(start, 3.5 * _scale, Color(PLATE, alpha))
			draw_circle(start, 2.5 * _scale, color)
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


## Where the names down one side sit: each level with its part where there is room, 30 apart, within the plate.
func _slots(list: Array) -> Array[float]:
	var gap := 30.0
	var y := 24.0 - gap
	var ys: Array[float] = []
	for an in list:
		y = maxf(an.key, y + gap)
		ys.append(y)
	var floor_y := PAD_SIZE.y - 24
	for i in range(ys.size() - 1, -1, -1):
		ys[i] = minf(ys[i], floor_y)
		floor_y -= gap
	return ys
