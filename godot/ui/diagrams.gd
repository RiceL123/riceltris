class_name InputDiagram
extends Control

const ACTION_COLORS := {
	"move_left": Color("4fd6e3"), "move_right": Color("4f8cf0"), "soft_drop": Color("62d468"),
	"hard_drop": Color("ef4f62"), "rotate_ccw": Color("f59b3d"), "rotate_cw": Color("f2d04b"),
	"rotate_180": Color("b05de0"), "hold": Color("ff7ac8"), "restart": Color("aab3c5"),
}

const KEYBOARD := [
	[[KEY_ESCAPE, "Esc", 1.0], [0, "", 0.5], [KEY_F1, "F1", 1.0], [KEY_F2, "F2", 1.0], [KEY_F3, "F3", 1.0], [KEY_F4, "F4", 1.0],
		[0, "", 0.5], [KEY_F5, "F5", 1.0], [KEY_F6, "F6", 1.0], [KEY_F7, "F7", 1.0], [KEY_F8, "F8", 1.0],
		[0, "", 0.5], [KEY_F9, "F9", 1.0], [KEY_F10, "F10", 1.0], [KEY_F11, "F11", 1.0], [KEY_F12, "F12", 1.0]],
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
	[[KEY_CTRL, "Ctrl", 1.25], [KEY_META, "Super", 1.25], [KEY_ALT, "Alt", 1.25], [KEY_SPACE, "Space", 6.25],
		[KEY_ALT, "Alt", 1.25], [KEY_META, "Super", 1.25], [KEY_MENU, "Menu", 1.25], [KEY_CTRL, "Ctrl", 1.25]],
]
const ARROWS := [[KEY_UP, "↑", 1, 0], [KEY_LEFT, "←", 0, 1], [KEY_DOWN, "↓", 1, 1], [KEY_RIGHT, "→", 2, 1]]
const MAIN_UNITS := 15.0
const TOTAL_UNITS := 18.5

var pad := false
var focus_action := ""


func _init(is_pad: bool) -> void:
	pad = is_pad
	custom_minimum_size = Vector2(0, 230 if is_pad else 210)
	size_flags_horizontal = Control.SIZE_EXPAND_FILL
	mouse_filter = Control.MOUSE_FILTER_IGNORE


func set_focus_action(action: String) -> void:
	focus_action = action
	queue_redraw()


func _actions_for(match_fn: Callable) -> Array:
	var out := []
	for action in ACTION_COLORS:
		for e in InputMap.action_get_events(action):
			if match_fn.call(e):
				out.append(action)
				break
	return out


func _cap(r: Rect2, label: String, actions: Array, font_size: int) -> void:
	var focused := focus_action != "" and focus_action in actions
	var dimmed := focus_action != "" and not focused
	var fill := Style.RAISED
	var border := Style.LINE
	var text := Style.MUTED
	if not actions.is_empty():
		var c: Color = ACTION_COLORS[actions[0]]
		fill = Color(c, 0.18 if dimmed else (0.55 if focused else 0.32))
		border = Color(c, 0.4) if dimmed else c
		text = Style.TEXT
	draw_rect(r, fill)
	draw_rect(r, border, false, 2.0 if focused else 1.0)
	if actions.size() > 1:
		var w := r.size.x / actions.size()
		for i in actions.size():
			draw_rect(Rect2(r.position.x + i * w, r.end.y - 4, w, 4), ACTION_COLORS[actions[i]])
	draw_string(Style.font(600), Vector2(r.position.x, r.get_center().y + font_size * 0.35), label,
		HORIZONTAL_ALIGNMENT_CENTER, r.size.x, font_size, text)


func _key_actions(code: Key) -> Array:
	return _actions_for(func(e): return e is InputEventKey and (e.physical_keycode == code or (e.physical_keycode == KEY_NONE and e.keycode == code)))


func _button_actions(b: JoyButton) -> Array:
	return _actions_for(func(e): return e is InputEventJoypadButton and e.button_index == b)


func _axis_actions(axis: JoyAxis, sign: float) -> Array:
	return _actions_for(func(e): return e is InputEventJoypadMotion and e.axis == axis and signf(e.axis_value) == sign)


func _draw() -> void:
	if pad:
		_draw_pad()
	else:
		_draw_keyboard()


func _draw_keyboard() -> void:
	var u := floorf(minf(size.x / TOTAL_UNITS, size.y / 6.6))
	var gap := maxf(2.0, u * 0.08)
	var origin := Vector2((size.x - TOTAL_UNITS * u) / 2.0, 0)
	var fs := int(u * 0.3)
	for row in KEYBOARD.size():
		var x := 0.0
		var y := row * u + (u * 0.25 if row > 0 else 0.0)
		for k in KEYBOARD[row]:
			var w: float = k[2] * u
			if k[0] != 0:
				_cap(Rect2(origin + Vector2(x, y), Vector2(w - gap, u - gap)), k[1], _key_actions(k[0]), fs)
			x += w
	var ax := origin.x + (MAIN_UNITS + 0.5) * u
	var ay := origin.y + 4.25 * u
	for a in ARROWS:
		_cap(Rect2(Vector2(ax + a[2] * u, ay + a[3] * u), Vector2(u - gap, u - gap)), a[1], _key_actions(a[0]), int(u * 0.4))


func _draw_pad() -> void:
	var h := size.y
	var w := minf(size.x, h * 2.0)
	var o := Vector2((size.x - w) / 2.0, 0)
	var s := w / 400.0
	var p := func(x: float, y: float) -> Vector2: return o + Vector2(x, y) * s
	var body := PackedVector2Array([p.call(80, 40), p.call(320, 40), p.call(372, 100), p.call(392, 200), p.call(350, 222),
		p.call(290, 160), p.call(110, 160), p.call(50, 222), p.call(8, 200), p.call(28, 100)])
	draw_colored_polygon(body, Style.SURFACE)
	draw_polyline(body + PackedVector2Array([body[0]]), Style.LINE, 1.5)
	var fs := int(13 * s)
	_cap(Rect2(p.call(70, 2), Vector2(70, 16) * s), "LT", _axis_actions(JOY_AXIS_TRIGGER_LEFT, 1.0), fs)
	_cap(Rect2(p.call(260, 2), Vector2(70, 16) * s), "RT", _axis_actions(JOY_AXIS_TRIGGER_RIGHT, 1.0), fs)
	_cap(Rect2(p.call(70, 21), Vector2(70, 16) * s), "LB", _button_actions(JOY_BUTTON_LEFT_SHOULDER), fs)
	_cap(Rect2(p.call(260, 21), Vector2(70, 16) * s), "RB", _button_actions(JOY_BUTTON_RIGHT_SHOULDER), fs)
	_cap(Rect2(p.call(160, 66), Vector2(36, 16) * s), "Back", _button_actions(JOY_BUTTON_BACK), int(10 * s))
	_cap(Rect2(p.call(204, 66), Vector2(36, 16) * s), "Start", _button_actions(JOY_BUTTON_START), int(10 * s))
	var d := 22.0
	var dc := Vector2(145, 138)
	_cap(Rect2(p.call(dc.x - d / 2, dc.y - d * 1.5), Vector2(d, d) * s), "↑", _button_actions(JOY_BUTTON_DPAD_UP), fs)
	_cap(Rect2(p.call(dc.x - d / 2, dc.y + d * 0.5), Vector2(d, d) * s), "↓", _button_actions(JOY_BUTTON_DPAD_DOWN), fs)
	_cap(Rect2(p.call(dc.x - d * 1.5, dc.y - d / 2), Vector2(d, d) * s), "←", _button_actions(JOY_BUTTON_DPAD_LEFT), fs)
	_cap(Rect2(p.call(dc.x + d * 0.5, dc.y - d / 2), Vector2(d, d) * s), "→", _button_actions(JOY_BUTTON_DPAD_RIGHT), fs)
	var fc := Vector2(305, 92)
	for f in [[JOY_BUTTON_Y, "Y", 0, -1], [JOY_BUTTON_A, "A", 0, 1], [JOY_BUTTON_X, "X", -1, 0], [JOY_BUTTON_B, "B", 1, 0]]:
		_cap(Rect2(p.call(fc.x + f[2] * d - d / 2, fc.y + f[3] * d - d / 2), Vector2(d, d) * s), f[1], _button_actions(f[0]), fs)
	_stick(p.call(92, 92), 22 * s, JOY_AXIS_LEFT_X, JOY_AXIS_LEFT_Y, JOY_BUTTON_LEFT_STICK, "L", fs)
	_stick(p.call(255, 140), 22 * s, JOY_AXIS_RIGHT_X, JOY_AXIS_RIGHT_Y, JOY_BUTTON_RIGHT_STICK, "R", fs)


func _stick(c: Vector2, r: float, ax: JoyAxis, ay: JoyAxis, press: JoyButton, label: String, fs: int) -> void:
	_cap(Rect2(c - Vector2(r, r) * 0.55, Vector2(r, r) * 1.1), label, _button_actions(press), fs)
	for dir in [[ax, -1.0, Vector2(-1, 0)], [ax, 1.0, Vector2(1, 0)], [ay, -1.0, Vector2(0, -1)], [ay, 1.0, Vector2(0, 1)]]:
		var acts := _axis_actions(dir[0], dir[1])
		var seg_c: Vector2 = c + dir[2] * r * 0.85
		var seg := Rect2(seg_c - Vector2(r, r) * 0.24, Vector2(r, r) * 0.48)
		_cap(seg, "", acts, fs)
