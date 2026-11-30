extends Node2D
## Godot frontend: draws the board(s), hold, next queue, stats and clear
## callouts, and hosts the settings menu (mode, handling, binds, Cold Clear).
## All game rules live in the Rust core (RiceltrisGame). In Versus on the web,
## Cold Clear runs in a Web Worker (cc-worker.js); this script relays messages.

const GHOST := 0x40
const SDF_INSTANT := 10000  # shown as ∞ (older settings stored 41)
# Fine control at the slow end, then a steep ramp: 500× is nearly instant.
const SDF_STEPS := [1, 2, 3, 4, 5, 6, 8, 10, 12, 15, 20, 25, 30, 40, 60, 80, 100, 150, 200, 300, 500, SDF_INSTANT]
const SETTINGS_PATH := "user://settings.cfg"

const PIECE_COLORS := [
	Color(0, 0, 0, 0),
	Color8(80, 220, 230), Color8(90, 110, 240), Color8(245, 160, 60), Color8(240, 215, 70),
	Color8(110, 215, 90), Color8(185, 90, 220), Color8(235, 80, 95), Color8(120, 120, 130),
]
const PIECE_LETTERS := ["", "I", "J", "L", "O", "S", "T", "Z"]
const GOLD := Color8(255, 205, 70)
const ORANGE := Color8(255, 145, 60)
const PINK := Color8(255, 120, 220)
const RED := Color8(240, 80, 80)
const DIM := Color8(110, 110, 125)

# InputMap action -> core GameAction id.
const ACTION_IDS := {
	"move_left": 0, "move_right": 1, "soft_drop": 2, "hard_drop": 3,
	"rotate_cw": 4, "rotate_ccw": 5, "rotate_180": 6, "hold": 7, "restart": 8,
}
const ACTION_ORDER := ["move_left", "move_right", "soft_drop", "hard_drop",
	"rotate_ccw", "rotate_cw", "rotate_180", "hold", "restart"]
const ACTION_LABELS := {
	"move_left": "Move left", "move_right": "Move right", "soft_drop": "Soft drop",
	"hard_drop": "Hard drop", "rotate_ccw": "Rotate CCW", "rotate_cw": "Rotate CW",
	"rotate_180": "Rotate 180", "hold": "Hold", "restart": "Retry",
}
# [label, RiceltrisGame mode, goal]
const MODES := [
	["40L Sprint", 1, 40], ["Cheese 10", 2, 10], ["Cheese 18", 2, 18],
	["Cheese 100", 2, 100], ["Zen", 0, 0], ["Versus Cold Clear", 3, 0],
]
# Cold Clear engine settings shown in the menu: [key, label, min, max, step, hint]
const BOT_PARAMS := [
	["node_limit", "Search limit", 0, 1000000, 1000, "nodes per move, 0 = unlimited"],
	["exploration", "Exploration", 0, 5, 0.05, "search breadth"],
	["holes", "Holes", -20, 20, 0.1, "penalty"],
	["height", "Height", -20, 20, 0.1, "penalty"],
	["well_depth", "Well depth", -20, 20, 0.1, "reward"],
	["quad", "Quad", -20, 20, 0.1, "reward"],
	["tspin_double", "T-spin double", -20, 20, 0.1, "reward"],
	["combo", "Combo", -20, 20, 0.1, "reward"],
	["back_to_back", "Back-to-back", -20, 20, 0.1, "reward"],
	["all_clear", "All clear", -50, 50, 0.5, "reward"],
]

## Controller-friendly number field shown as "<  value  >": left/right change
## the value (hold to repeat, speeding up), up/down move focus as usual.
## With a mouse, click the left or right half.
class Stepper extends Button:
	signal value_changed(v: float)
	var value := 0.0
	var lo := 0.0
	var hi := 1.0
	var step := 1.0
	var ladder: Array = []  # optional fixed values to step through
	var fmt: Callable = func(v: float) -> String: return "%.0f" % v
	var held_dir := 0
	var held_for := 0.0
	var repeat_at := 0.0

	func _init() -> void:
		focus_mode = Control.FOCUS_ALL
		alignment = HORIZONTAL_ALIGNMENT_CENTER

	func set_value_no_signal(v: float) -> void:
		value = v
		text = "<    %s    >" % fmt.call(value)

	func nudge(d: int) -> void:
		if disabled:
			return
		var v := value
		if ladder.size() > 0:
			var i := 0
			for j in ladder.size():
				if ladder[j] <= value + 1e-6:
					i = j
			v = ladder[clampi(i + d, 0, ladder.size() - 1)]
		else:
			v = clampf(snappedf(value + d * step, step), lo, hi)
		if v != value:
			set_value_no_signal(v)
			value_changed.emit(value)

	func _gui_input(e: InputEvent) -> void:
		var d := 0
		if e.is_action_pressed("ui_left"):
			d = -1
		elif e.is_action_pressed("ui_right"):
			d = 1
		elif e is InputEventMouseButton and e.pressed and e.button_index == MOUSE_BUTTON_LEFT:
			nudge(-1 if e.position.x < size.x / 2 else 1)
			accept_event()
			return
		if d != 0:
			nudge(d)
			held_dir = d
			held_for = 0.0
			repeat_at = 0.35
			accept_event()

	func _process(delta: float) -> void:
		if held_dir == 0:
			return
		if not has_focus() or not Input.is_action_pressed("ui_left" if held_dir < 0 else "ui_right"):
			held_dir = 0
			return
		held_for += delta
		while held_for >= repeat_at:
			# Faster after a second of holding: 5 steps per repeat.
			for _i in (5 if held_for > 1.0 and ladder.is_empty() else 1):
				nudge(held_dir)
			repeat_at += 0.06


var game := RiceltrisGame.new()
var board := PackedByteArray()
var stats := {}
var cfg := {
	"mode": 0, "das": 100.0, "arr": 0.0, "sdf": 10000.0,
	"bot_turn_based": true, "bot_pps": 1.5, "bot_think": 0.0,
}
var bot_params := {}  # Cold Clear engine settings changed from their defaults
var bot_board := PackedByteArray()
var bot_stats := {}
var bot_callout: Array = []
var bot_callout_at := -100.0
var bot_flashes: Array = []
var bot_param_spins := {}
var menu_columns: Array = []
var menu_hint: Label
# Live graph data: flat [t_ms, pps, apm, ...] (see RiceltrisGame.get_history).
var history := PackedFloat32Array()
var bot_history := PackedFloat32Array()
const YOU_LINE := Color8(130, 150, 255)
# Web: Cold Clear's Web Worker and the JS callback receiving its messages.
var worker: JavaScriptObject
var worker_callback: JavaScriptObject
var source_ids := {}
# Stick directions currently held, by "device:axis:action" (see _stick_input).
var stick_held := {}
const STICK_DEADZONE := 0.5
var callout: Array = []  # [[text, color], ...]
var callout_at := -100.0
var finesse_at := -100.0
var go_at := -100.0
var flashes: Array = []  # [[rows: PackedByteArray, t: float], ...]
const FLASH_TIME := 0.15
var capture_action := ""
var capture_kind := "key"

var menu: PanelContainer
var bind_buttons := {}
var sdf_label: Label
var font: Font


# ------------------------------------------------------------------ setup

func _ready() -> void:
	font = ThemeDB.fallback_font
	Input.use_accumulated_input = false
	_default_bindings()
	_controller_ui()
	_load_settings()
	_build_menu()
	_apply_handling()
	if RiceltrisGame.bot_external() and OS.has_feature("web"):
		worker = JavaScriptBridge.create_object("Worker", "cc-worker.js")
		worker_callback = JavaScriptBridge.create_callback(_on_worker_message)
		worker.onmessage = worker_callback
	_new_game()


func _on_worker_message(args: Array) -> void:
	game.bot_deliver(str(args[0].data))


func _key(code: Key) -> InputEventKey:
	var e := InputEventKey.new()
	e.physical_keycode = code
	return e


func _btn(b: JoyButton) -> InputEventJoypadButton:
	var e := InputEventJoypadButton.new()
	e.button_index = b
	e.device = -1
	return e


func _axis(a: JoyAxis, v: float) -> InputEventJoypadMotion:
	var e := InputEventJoypadMotion.new()
	e.axis = a
	e.axis_value = v
	e.device = -1
	return e


func _default_events() -> Dictionary:
	# TETR.IO keyboard defaults + Xbox-style controller layout.
	return {
		"move_left": [_key(KEY_LEFT), _btn(JOY_BUTTON_DPAD_LEFT), _axis(JOY_AXIS_LEFT_X, -1.0)],
		"move_right": [_key(KEY_RIGHT), _btn(JOY_BUTTON_DPAD_RIGHT), _axis(JOY_AXIS_LEFT_X, 1.0)],
		"soft_drop": [_key(KEY_DOWN), _btn(JOY_BUTTON_DPAD_DOWN), _axis(JOY_AXIS_LEFT_Y, 1.0)],
		"hard_drop": [_key(KEY_SPACE), _btn(JOY_BUTTON_DPAD_UP)],
		"rotate_ccw": [_key(KEY_Z), _btn(JOY_BUTTON_A)],
		"rotate_cw": [_key(KEY_X), _key(KEY_UP), _btn(JOY_BUTTON_B)],
		"rotate_180": [_key(KEY_A), _btn(JOY_BUTTON_Y)],
		"hold": [_key(KEY_C), _key(KEY_SHIFT), _btn(JOY_BUTTON_LEFT_SHOULDER), _btn(JOY_BUTTON_RIGHT_SHOULDER)],
		"restart": [_key(KEY_R), _btn(JOY_BUTTON_BACK)],
	}


## Godot's built-in UI actions have no controller buttons for accept / cancel
## (only Enter/Space and Escape), so menus couldn't be used with a controller.
## Map A = accept and B = back, like every console menu.
func _controller_ui() -> void:
	for pair in [["ui_accept", JOY_BUTTON_A], ["ui_cancel", JOY_BUTTON_B]]:
		var e := _btn(pair[1])
		if not InputMap.action_has_event(pair[0], e):
			InputMap.action_add_event(pair[0], e)


func _default_bindings() -> void:
	var defaults := _default_events()
	for action in ACTION_ORDER:
		if InputMap.has_action(action):
			InputMap.action_erase_events(action)
		else:
			InputMap.add_action(action, 0.5)
		for e in defaults[action]:
			InputMap.action_add_event(action, e)
	if not InputMap.has_action("menu"):
		InputMap.add_action("menu")
		InputMap.action_add_event("menu", _key(KEY_ESCAPE))
		InputMap.action_add_event("menu", _btn(JOY_BUTTON_START))


func _load_settings() -> void:
	var f := ConfigFile.new()
	if f.load(SETTINGS_PATH) != OK:
		return
	for k in cfg:
		cfg[k] = f.get_value("handling", k, cfg[k])
	if cfg.sdf == 41.0:
		cfg.sdf = float(SDF_INSTANT)  # older settings stored "instant" as 41
	bot_params = f.get_value("cold_clear", "params", {})
	for key in bot_params:
		game.set_bot_param(key, bot_params[key])
	for action in ACTION_ORDER:
		var events = f.get_value("bindings", action, null)
		if events is Array:
			InputMap.action_erase_events(action)
			for e in events:
				if e is InputEvent:
					InputMap.action_add_event(action, e)


func _save_settings() -> void:
	var f := ConfigFile.new()
	for k in cfg:
		f.set_value("handling", k, cfg[k])
	f.set_value("cold_clear", "params", bot_params)
	for action in ACTION_ORDER:
		f.set_value("bindings", action, InputMap.action_get_events(action))
	f.save(SETTINGS_PATH)


func _apply_handling() -> void:
	game.set_handling(cfg.das, cfg.arr, cfg.sdf)
	game.set_bot_speed(cfg.bot_turn_based, cfg.bot_pps)
	game.set_bot_think(cfg.bot_think)


func _new_game() -> void:
	var m: Array = MODES[clampi(int(cfg.mode), 0, MODES.size() - 1)]
	game.reset(Time.get_ticks_usec(), m[1], m[2])
	callout = []
	bot_callout = []
	bot_flashes = []


# ------------------------------------------------------------------ menu

func _menu_theme() -> Theme:
	var t := Theme.new()
	t.default_font_size = 15
	var mk := func(bg: Color, border := Color(0, 0, 0, 0)) -> StyleBoxFlat:
		var sb := StyleBoxFlat.new()
		sb.bg_color = bg
		sb.border_color = border
		sb.set_border_width_all(1 if border.a > 0 else 0)
		sb.set_corner_radius_all(5)
		sb.content_margin_left = 12
		sb.content_margin_right = 12
		sb.content_margin_top = 4
		sb.content_margin_bottom = 4
		return sb
	t.set_stylebox("normal", "Button", mk.call(Color8(34, 34, 48)))
	t.set_stylebox("hover", "Button", mk.call(Color8(48, 48, 68)))
	t.set_stylebox("pressed", "Button", mk.call(Color8(78, 84, 150)))
	t.set_stylebox("hover_pressed", "Button", mk.call(Color8(88, 94, 165)))
	var focus: StyleBoxFlat = mk.call(Color(0.55, 0.6, 1.0, 0.22), Color8(175, 185, 255))
	focus.set_border_width_all(2)
	t.set_stylebox("focus", "Button", focus)
	t.set_stylebox("normal", "LineEdit", mk.call(Color8(28, 28, 40)))
	t.set_stylebox("focus", "LineEdit", mk.call(Color8(28, 28, 40), Color8(150, 160, 255)))
	t.set_color("font_color", "Label", Color8(215, 215, 225))
	return t


func _section(parent: Control, title: String) -> void:
	var gap := Control.new()
	gap.custom_minimum_size.y = 6
	parent.add_child(gap)
	var l := Label.new()
	l.text = title
	l.add_theme_font_size_override("font_size", 12)
	l.add_theme_color_override("font_color", DIM)
	parent.add_child(l)


func _build_menu() -> void:
	var layer := CanvasLayer.new()
	add_child(layer)
	var menu_btn := Button.new()
	menu_btn.text = "Menu  (Esc / Start)"
	menu_btn.theme = _menu_theme()
	menu_btn.focus_mode = Control.FOCUS_NONE
	menu_btn.set_anchors_and_offsets_preset(Control.PRESET_TOP_RIGHT, Control.PRESET_MODE_MINSIZE, 12)
	menu_btn.grow_horizontal = Control.GROW_DIRECTION_BEGIN
	menu_btn.pressed.connect(func(): _close_menu() if menu.visible else _open_menu())
	layer.add_child(menu_btn)

	menu = PanelContainer.new()
	menu.visible = false
	menu.theme = _menu_theme()
	var bg := StyleBoxFlat.new()
	bg.bg_color = Color8(20, 20, 30, 250)
	bg.border_color = Color8(70, 70, 100)
	bg.set_border_width_all(1)
	bg.set_corner_radius_all(10)
	bg.set_content_margin_all(20)
	menu.add_theme_stylebox_override("panel", bg)
	layer.add_child(menu)
	var vb := VBoxContainer.new()
	vb.add_theme_constant_override("separation", 4)
	menu.add_child(vb)

	var head := HBoxContainer.new()
	vb.add_child(head)
	var title := Label.new()
	title.text = "MENU"
	title.add_theme_font_size_override("font_size", 20)
	title.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	head.add_child(title)
	var resume := Button.new()
	resume.text = "Resume   Esc / B"
	resume.pressed.connect(_close_menu)
	head.add_child(resume)

	_section(vb, "MODE")
	var modes := HFlowContainer.new()
	modes.add_theme_constant_override("h_separation", 6)
	vb.add_child(modes)
	var group := ButtonGroup.new()
	for i in MODES.size():
		var mb := Button.new()
		mb.text = MODES[i][0]
		mb.toggle_mode = true
		mb.button_group = group
		mb.button_pressed = i == int(cfg.mode)
		mb.pressed.connect(func():
			cfg.mode = i
			_save_settings()
			_new_game()
			_close_menu())
		modes.add_child(mb)

	var cols := HBoxContainer.new()
	cols.add_theme_constant_override("separation", 32)
	vb.add_child(cols)
	var left := VBoxContainer.new()
	left.add_theme_constant_override("separation", 4)
	cols.add_child(left)
	var right := VBoxContainer.new()
	right.add_theme_constant_override("separation", 4)
	cols.add_child(right)
	_build_bot_settings(right)
	menu_columns = [left, right]
	var hint := Label.new()
	hint.text = "Controller:  D-pad move   A select   < > change value   LB / RB switch column   B back"
	hint.add_theme_color_override("font_color", DIM)
	hint.add_theme_font_size_override("font_size", 12)
	menu_hint = hint
	vb = left

	_section(vb, "HANDLING")
	var grid := GridContainer.new()
	grid.columns = 3
	grid.add_theme_constant_override("h_separation", 16)
	vb.add_child(grid)
	_row(grid, "DAS", _spin(0, 500, cfg.das, func(v): cfg.das = v), "ms")
	_row(grid, "ARR", _spin(0, 100, cfg.arr, func(v): cfg.arr = v), "ms  (0 = instant)")
	sdf_label = Label.new()
	var sdf := _spin(1, SDF_INSTANT, cfg.sdf, func(v):
		cfg.sdf = v
		_update_sdf_label())
	sdf.ladder = SDF_STEPS
	sdf.fmt = func(v: float) -> String: return "∞" if v >= SDF_INSTANT else "%d×" % int(v)
	sdf.set_value_no_signal(cfg.sdf)
	_row(grid, "SDF", sdf, "", sdf_label)
	_update_sdf_label()

	_section(vb, "CONTROLS  -  click a cell, then press a key / button")
	var binds := GridContainer.new()
	binds.columns = 4
	binds.add_theme_constant_override("h_separation", 8)
	vb.add_child(binds)
	for h in ["", "Keyboard", "Controller", ""]:
		var hl := Label.new()
		hl.text = h
		hl.add_theme_color_override("font_color", DIM)
		hl.add_theme_font_size_override("font_size", 12)
		binds.add_child(hl)
	for action in ACTION_ORDER:
		var l := Label.new()
		l.text = ACTION_LABELS[action]
		l.custom_minimum_size.x = 110
		binds.add_child(l)
		for kind in ["key", "pad"]:
			var b := Button.new()
			b.custom_minimum_size.x = 170
			b.alignment = HORIZONTAL_ALIGNMENT_LEFT
			b.clip_text = true
			b.pressed.connect(func(): _start_capture(action, kind))
			binds.add_child(b)
			bind_buttons[action + ":" + kind] = b
		var c := Button.new()
		c.text = "×"
		c.tooltip_text = "Clear"
		c.pressed.connect(func():
			InputMap.action_erase_events(action)
			_save_settings()
			_refresh_binds())
		binds.add_child(c)

	var foot := HBoxContainer.new()
	vb.add_child(foot)
	var spacer := Control.new()
	spacer.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	foot.add_child(spacer)
	var reset := Button.new()
	reset.text = "Reset controls"
	reset.flat = true
	reset.pressed.connect(func():
		_default_bindings()
		_save_settings()
		_refresh_binds())
	foot.add_child(reset)
	_refresh_binds()
	# The hint goes at the very bottom of the whole menu (the panel's top VBox).
	menu.get_child(0).add_child(menu_hint)


func _build_bot_settings(vb: VBoxContainer) -> void:
	_section(vb, "VERSUS")
	var grid := GridContainer.new()
	grid.columns = 3
	grid.add_theme_constant_override("h_separation", 16)
	vb.add_child(grid)
	var turn := CheckButton.new()
	turn.text = "Turn-based"
	turn.button_pressed = cfg.bot_turn_based
	var pps := _spin(0.2, 10, cfg.bot_pps, func(v): cfg.bot_pps = v, 0.1)
	pps.disabled = cfg.bot_turn_based
	turn.toggled.connect(func(on):
		cfg.bot_turn_based = on
		pps.disabled = on
		_apply_handling()
		_save_settings())
	_row(grid, "Speed", turn, "1 piece per yours")
	_row(grid, "PPS", pps, "when not turn-based")
	_row(grid, "Think", _spin(0, 5000, cfg.bot_think, func(v): cfg.bot_think = v, 50.0), "ms pause per move")

	_section(vb, "COLD CLEAR")
	var g2 := GridContainer.new()
	g2.columns = 3
	g2.add_theme_constant_override("h_separation", 16)
	vb.add_child(g2)
	var current: Dictionary = game.get_bot_params()
	for p in BOT_PARAMS:
		var key: String = p[0]
		var s := _spin(p[2], p[3], current[key], func(_v): pass, p[4])
		if key == "node_limit":
			s.ladder = [0, 1000, 2500, 5000, 10000, 25000, 50000, 100000, 250000, 500000, 1000000]
			s.fmt = func(v: float) -> String: return "unlimited" if v <= 0 else ("%dk" % int(v / 1000))
			s.set_value_no_signal(current[key])
		s.value_changed.connect(func(v):
			game.set_bot_param(key, v)
			bot_params[key] = v
			_save_settings())
		bot_param_spins[key] = s
		_row(g2, p[1], s, p[5])
	var reset := Button.new()
	reset.text = "Reset Cold Clear"
	reset.flat = true
	reset.pressed.connect(func():
		game.reset_bot_params()
		bot_params = {}
		var defaults: Dictionary = game.get_bot_params()
		for key in bot_param_spins:
			bot_param_spins[key].set_value_no_signal(defaults[key])
		_save_settings())
	vb.add_child(reset)


func _row(grid: GridContainer, label: String, control: Control, hint: String, hint_label: Label = null) -> void:
	var l := Label.new()
	l.text = label
	l.custom_minimum_size.x = 60
	grid.add_child(l)
	control.custom_minimum_size.x = 120
	grid.add_child(control)
	var h := hint_label if hint_label else Label.new()
	if hint != "":
		h.text = hint
	h.add_theme_color_override("font_color", DIM)
	grid.add_child(h)


func _spin(lo: float, hi: float, value: float, on_change: Callable, step := 1.0) -> Stepper:
	var s := Stepper.new()
	s.lo = lo
	s.hi = hi
	s.step = step
	var decimals := 0 if step >= 1.0 else (1 if step >= 0.1 else 2)
	s.fmt = func(v: float) -> String: return ("%." + str(decimals) + "f") % v
	s.set_value_no_signal(value)
	s.value_changed.connect(func(v):
		on_change.call(v)
		_apply_handling()
		_save_settings())
	return s


func _update_sdf_label() -> void:
	if sdf_label:
		sdf_label.text = "instant" if cfg.sdf >= SDF_INSTANT else "soft drop speed"


func _open_menu() -> void:
	game.release_all()
	stick_held = {}
	menu.visible = true
	var vp := get_viewport_rect().size
	menu.reset_size()
	var k := minf(1.0, (vp.y - 16.0) / menu.size.y)
	menu.scale = Vector2(k, k)
	menu.position = (vp - menu.size * k) / 2
	(menu.find_children("*", "Button", true, false)[0] as Button).grab_focus()


func _close_menu() -> void:
	capture_action = ""
	menu.visible = false
	# Don't let Space / Enter / A keep activating a hidden menu button.
	get_viewport().gui_release_focus()


func _event_label(e: InputEvent) -> String:
	if e is InputEventKey:
		var code: Key = e.physical_keycode if e.physical_keycode != KEY_NONE else e.keycode
		return OS.get_keycode_string(code)
	if e is InputEventJoypadButton:
		return {
			JOY_BUTTON_A: "(A)", JOY_BUTTON_B: "(B)", JOY_BUTTON_X: "(X)", JOY_BUTTON_Y: "(Y)",
			JOY_BUTTON_LEFT_SHOULDER: "LB", JOY_BUTTON_RIGHT_SHOULDER: "RB", JOY_BUTTON_BACK: "Back",
			JOY_BUTTON_START: "Start", JOY_BUTTON_DPAD_UP: "DPad-Up", JOY_BUTTON_DPAD_DOWN: "DPad-Down",
			JOY_BUTTON_DPAD_LEFT: "DPad-Left", JOY_BUTTON_DPAD_RIGHT: "DPad-Right", JOY_BUTTON_LEFT_STICK: "LS",
			JOY_BUTTON_RIGHT_STICK: "RS",
		}.get(e.button_index, "Btn%d" % e.button_index)
	if e is InputEventJoypadMotion:
		var neg: bool = e.axis_value < 0
		match e.axis:
			JOY_AXIS_LEFT_X: return "LStick-Left" if neg else "LStick-Right"
			JOY_AXIS_LEFT_Y: return "LStick-Up" if neg else "LStick-Down"
			JOY_AXIS_RIGHT_X: return "RStick-Left" if neg else "RStick-Right"
			JOY_AXIS_RIGHT_Y: return "RStick-Up" if neg else "RStick-Down"
			JOY_AXIS_TRIGGER_LEFT: return "LT"
			JOY_AXIS_TRIGGER_RIGHT: return "RT"
	return e.as_text()


func _is_pad(e: InputEvent) -> bool:
	return e is InputEventJoypadButton or e is InputEventJoypadMotion


func _refresh_binds() -> void:
	for action in ACTION_ORDER:
		for kind in ["key", "pad"]:
			var parts: Array[String] = []
			for e in InputMap.action_get_events(action):
				if _is_pad(e) == (kind == "pad"):
					parts.append(_event_label(e))
			var b: Button = bind_buttons[action + ":" + kind]
			var capturing: bool = capture_action == action and capture_kind == kind
			b.text = ("press a %s…" % ("button" if kind == "pad" else "key")) if capturing else "   ".join(parts)


func _start_capture(action: String, kind: String) -> void:
	capture_action = action
	capture_kind = kind
	_refresh_binds()


## Returns a clean, device-agnostic copy of `e` suitable for binding, or null.
func _bindable(e: InputEvent) -> InputEvent:
	if e is InputEventKey and e.pressed and not e.echo:
		return _key(e.physical_keycode if e.physical_keycode != KEY_NONE else e.keycode)
	if e is InputEventJoypadButton and e.pressed:
		return _btn(e.button_index)
	if e is InputEventJoypadMotion and absf(e.axis_value) > 0.6:
		return _axis(e.axis, signf(e.axis_value))
	return null


func _input(event: InputEvent) -> void:
	if capture_action == "":
		return
	if event.is_action_pressed("menu"):
		capture_action = ""
		_refresh_binds()
		get_viewport().set_input_as_handled()
		return
	var b := _bindable(event)
	if b == null or _is_pad(b) != (capture_kind == "pad"):
		return
	for action in ACTION_ORDER:
		for existing in InputMap.action_get_events(action):
			if _event_label(existing) == _event_label(b):
				InputMap.action_erase_event(action, existing)
	InputMap.action_add_event(capture_action, b)
	capture_action = ""
	_save_settings()
	_refresh_binds()
	get_viewport().set_input_as_handled()


# ------------------------------------------------------------------ gameplay input

func _source_id(event: InputEvent, action: String) -> int:
	var key := ""
	if event is InputEventKey:
		key = "k%d" % event.physical_keycode
	elif event is InputEventJoypadButton:
		key = "b%d_%d" % [event.device, event.button_index]
	elif event is InputEventJoypadMotion:
		key = "a%d_%d_%s" % [event.device, event.axis, action]
	else:
		key = event.as_text()
	if not source_ids.has(key):
		source_ids[key] = source_ids.size() % 256
	return source_ids[key]


func _unhandled_input(event: InputEvent) -> void:
	if event.is_action_pressed("menu"):
		if menu.visible:
			_close_menu()
		else:
			_open_menu()
		get_viewport().set_input_as_handled()
		return
	if menu.visible:
		if event.is_action_pressed("ui_cancel"):  # Esc / controller B
			_close_menu()
			get_viewport().set_input_as_handled()
		elif event is InputEventJoypadButton and event.pressed and menu_columns.size() == 2:
			var col := -1
			if event.button_index == JOY_BUTTON_LEFT_SHOULDER:
				col = 0
			elif event.button_index == JOY_BUTTON_RIGHT_SHOULDER:
				col = 1
			if col >= 0:
				for c in (menu_columns[col] as Control).find_children("*", "Button", true, false):
					if (c as Button).focus_mode != Control.FOCUS_NONE and not (c as Button).disabled:
						(c as Button).grab_focus()
						break
				get_viewport().set_input_as_handled()
		return
	if event is InputEventKey and event.echo:
		return  # the core does its own DAS/ARR
	if event is InputEventJoypadMotion:
		_stick_input(event)
		return
	for action in ACTION_ORDER:
		var pressed := event.is_action_pressed(action)
		if pressed or event.is_action_released(action):
			game.push_input(ACTION_IDS[action], pressed, _source_id(event, action))


## Analog sticks / triggers. Godot only reports an axis action as released when
## the stick passes back through its deadzone *on the same side*, so a quick
## flick from down to up could leave soft drop held forever. Track each bound
## direction ourselves and release it as soon as the stick isn't pushed that way.
func _stick_input(event: InputEventJoypadMotion) -> void:
	for action in ACTION_ORDER:
		for bound in InputMap.action_get_events(action):
			if not (bound is InputEventJoypadMotion) or bound.axis != event.axis:
				continue
			var key := "%d:%d:%s:%d" % [event.device, event.axis, action, signi(int(signf(bound.axis_value)))]
			var want: bool = signf(event.axis_value) == signf(bound.axis_value) and absf(event.axis_value) >= STICK_DEADZONE
			if want != stick_held.get(key, false):
				stick_held[key] = want
				game.push_input(ACTION_IDS[action], want, _source_id_for(key))


func _source_id_for(key: String) -> int:
	if not source_ids.has(key):
		source_ids[key] = source_ids.size() % 256
	return source_ids[key]


# ------------------------------------------------------------------ frame

func _process(delta: float) -> void:
	if not menu.visible:
		game.tick(delta)
	var now := Time.get_ticks_msec() / 1000.0
	for ev in game.pop_events():
		match ev.type:
			"clear":
				callout = _callout_for(ev)
				callout_at = now
			"finesse_fault":
				finesse_at = now
			"lines_cleared":
				flashes.append([ev.rows, now])
			"started":
				callout = []
				go_at = now
			"sound":
				pass  # Phase 4: route to AudioStreamPlayers.
	if worker:
		for msg in game.bot_take_messages():
			worker.postMessage(msg)
	for ev in game.pop_bot_events():
		match ev.type:
			"clear":
				bot_callout = _callout_for(ev)
				bot_callout_at = now
			"lines_cleared":
				bot_flashes.append([ev.rows, now])
	board = game.get_board_bytes()
	stats = game.get_stats()
	history = game.get_history()
	bot_history = game.get_bot_history() if stats.versus else PackedFloat32Array()
	if stats.versus:
		bot_board = game.get_bot_board_bytes()
		bot_stats = game.get_bot_stats()
	queue_redraw()


func _callout_for(ev: Dictionary) -> Array:
	var out := []
	if ev.b2b_bonus:
		out.append(["B2B ×%d" % ev.b2b, GOLD])
	var color: Color = Color.WHITE
	if ev.spin != "none":
		color = PIECE_COLORS[ev.piece]
	elif ev.lines >= 4:
		color = PIECE_COLORS[1]
	if ev.title != "":
		out.append([ev.title, color])
	if ev.combo >= 1:
		out.append(["%d COMBO" % ev.combo, ORANGE])
	if ev.all_clear:
		out.append(["ALL CLEAR", PINK])
	if ev.attack > 0:
		out.append(["+%d" % ev.attack, RED])
	return out


func _fmt_time(ms: float) -> String:
	var t := int(ms)
	return "%d:%02d.%03d" % [t / 60000, (t / 1000) % 60, t % 1000]


func _draw_text(pos: Vector2, text: String, size: int, color: Color, width := -1.0,
		align := HORIZONTAL_ALIGNMENT_LEFT) -> void:
	draw_string(font, pos, text, align, width, size, color)


func _draw_mini(kind: int, origin: Vector2, mini: float, color: Color) -> void:
	var cells := RiceltrisGame.piece_cells(kind)
	var w := 0
	for i in range(0, cells.size(), 2):
		w = maxi(w, cells[i] + 1)
	var offset := Vector2((4 - w) * mini / 2.0, 0)
	for i in range(0, cells.size(), 2):
		draw_rect(Rect2(origin + offset + Vector2(cells[i], cells[i + 1]) * mini, Vector2(mini, mini)), color)


## Field background, corner marks, cells, line-clear flash and frame.
func _draw_board(bytes: PackedByteArray, pos: Vector2, cell: float, fl: Array) -> Rect2:
	var w := RiceltrisGame.BOARD_WIDTH
	var h := RiceltrisGame.BOARD_HEIGHT
	var above := RiceltrisGame.SHOWN_ABOVE
	var field := Rect2(pos + Vector2(0, above * cell), Vector2(w, h - above) * cell)
	draw_rect(field, Color8(18, 18, 26))
	# Small + on each interior grid corner whose four cells are all empty.
	var arm := maxf(2.0, cell * 0.13)
	var thick := maxf(1.0, roundf(cell * 0.05))
	for gy in range(above + 1, h):
		for gx in range(1, w):
			if bytes[gy * w + gx] or bytes[gy * w + gx - 1] or bytes[(gy - 1) * w + gx] or bytes[(gy - 1) * w + gx - 1]:
				continue
			var p := pos + Vector2(gx, gy) * cell
			draw_line(p - Vector2(arm, 0), p + Vector2(arm, 0), Color8(62, 62, 80), thick)
			draw_line(p - Vector2(0, arm), p + Vector2(0, arm), Color8(62, 62, 80), thick)
	draw_rect(field, DIM, false, 2.0)
	for i in bytes.size():
		var c := bytes[i]
		if c == 0:
			continue
		var col: Color = PIECE_COLORS[c & 0x0f]
		draw_rect(Rect2(pos + Vector2(i % w, i / w) * cell, Vector2(cell, cell)), Color(col, 0.25) if c & GHOST else col)
	# Line-clear flash: white, fading out fast (visual only).
	var now := Time.get_ticks_msec() / 1000.0
	for f in fl:
		var t: float = now - f[1]
		if t >= FLASH_TIME:
			continue
		var k: float = 1.0 - t / FLASH_TIME
		for r in f[0]:
			draw_rect(Rect2(pos + Vector2(0, r * cell), Vector2(w * cell, cell)), Color(1, 1, 1, k * k))
	return field


## Incoming garbage: a red bar beside the field, one cell tall per line.
func _draw_meter(field: Rect2, pending: int, cell: float) -> void:
	if pending <= 0:
		return
	var hgt := minf(pending * cell, field.size.y)
	draw_rect(Rect2(field.position.x - cell * 0.4, field.end.y - hgt, cell * 0.25, hgt), RED)


func _draw_center(field: Rect2, text: String, size: int, color: Color, dy := 0.0) -> void:
	var c := field.get_center()
	_draw_text(Vector2(field.position.x, c.y + dy), text, size, color, field.size.x, HORIZONTAL_ALIGNMENT_CENTER)


func _draw_callout(entries: Array, at: float, x: float, y: float, width: float, fs: int) -> float:
	var now := Time.get_ticks_msec() / 1000.0
	if now - at >= 1.6:
		return y
	var alpha := clampf(1.6 - (now - at), 0.0, 1.0)
	for entry in entries:
		_draw_text(Vector2(x, y), entry[0], int(fs * 1.25), Color(entry[1], alpha), width, HORIZONTAL_ALIGNMENT_CENTER)
		y += fs * 1.6
	return y


## A live line graph of one metric (index 1 = PPS, 2 = APM in the history
## triples): you in blue, Cold Clear in gold.
func _draw_graph(r: Rect2, name: String, idx: int, decimals: int, min_top: float, fs: int) -> void:
	var series := [[history, YOU_LINE]]
	if bot_history.size() > 0:
		series.append([bot_history, GOLD])
	var max_t := 10000.0
	var max_v := min_top
	for sr in series:
		var hist: PackedFloat32Array = sr[0]
		for i in range(0, hist.size(), 3):
			max_t = maxf(max_t, hist[i])
			max_v = maxf(max_v, hist[i + idx])
	max_v = ceilf(max_v * 1.15)
	var header := fs * 1.3
	var plot := Rect2(r.position + Vector2(0, header), r.size - Vector2(0, header))
	draw_rect(plot, Color8(18, 18, 26))
	draw_rect(plot, Color8(50, 50, 66), false, 1.0)
	# Title with current values.
	var x := r.position.x
	var tsize := int(fs * 0.85)
	_draw_text(Vector2(x, r.position.y + fs), name, tsize, DIM)
	x += font.get_string_size(name + "  ", HORIZONTAL_ALIGNMENT_LEFT, -1, tsize).x
	for sr in series:
		var hist: PackedFloat32Array = sr[0]
		var cur := hist[hist.size() - 3 + idx] if hist.size() >= 3 else 0.0
		var txt := ("%." + str(decimals) + "f") % cur
		_draw_text(Vector2(x, r.position.y + fs), txt, tsize, sr[1])
		x += font.get_string_size(txt + "  ", HORIZONTAL_ALIGNMENT_LEFT, -1, tsize).x
	_draw_text(plot.position + Vector2(3, fs * 0.75), "%d" % max_v, int(fs * 0.6), DIM)
	for sr in series:
		var hist: PackedFloat32Array = sr[0]
		var pts := PackedVector2Array()
		for i in range(0, hist.size(), 3):
			pts.append(plot.position + Vector2(hist[i] / max_t * plot.size.x, plot.size.y * (1.0 - hist[i + idx] / max_v)))
		if pts.size() >= 2:
			draw_polyline(pts, sr[1], maxf(1.5, fs * 0.12), true)


func _draw() -> void:
	if stats.is_empty():
		return
	var w := RiceltrisGame.BOARD_WIDTH
	var h := RiceltrisGame.BOARD_HEIGHT
	var above := RiceltrisGame.SHOWN_ABOVE
	var versus: bool = stats.versus and not bot_stats.is_empty() and bot_board.size() == board.size()
	# Layout in cells: [side 7][board 10][next 5]([bot board 10][bot panel 7]),
	# scaled so the boards take ~96% of the window height.
	var vp := get_viewport_rect().size
	var total := 39.0 if versus else 24.0
	var cell := floorf(minf(vp.y * 0.96 / h, vp.x / (total + 1.0)))
	if cell < 6:
		return
	var mini := floorf(cell * 0.62)
	var side := cell * 7.0
	var x0 := floorf((vp.x - (total - (0.0 if versus else 2.0)) * cell) / 2.0)
	var board_pos := Vector2(x0 + side, floorf((vp.y - h * cell) / 2.0))
	var left_x := x0
	var right_x := board_pos.x + w * cell + cell * 0.8
	var fs := int(cell * 0.6)
	var now := Time.get_ticks_msec() / 1000.0
	flashes = flashes.filter(func(f): return now - f[1] < FLASH_TIME)
	bot_flashes = bot_flashes.filter(func(f): return now - f[1] < FLASH_TIME)

	var field := _draw_board(board, board_pos, cell, flashes)
	_draw_meter(field, stats.pending, cell)

	# Hold + next
	var top := board_pos.y + above * cell
	_draw_text(Vector2(left_x, top + fs), "HOLD", fs, DIM, side - cell, HORIZONTAL_ALIGNMENT_CENTER)
	if stats.hold > 0:
		var hold_x := left_x + (side - cell - 4 * mini) / 2.0
		_draw_mini(stats.hold, Vector2(hold_x, top + fs * 1.6), mini, DIM if stats.hold_used else PIECE_COLORS[stats.hold])
	_draw_text(Vector2(right_x, top + fs), "NEXT", fs, DIM, 4 * mini, HORIZONTAL_ALIGNMENT_CENTER)
	var nxt: PackedByteArray = stats.next
	for i in nxt.size():
		_draw_mini(nxt[i], Vector2(right_x, top + fs * 1.6 + i * 3 * mini), mini, PIECE_COLORS[nxt[i]])

	# Live graphs under the queue (between the boards in versus).
	var gx := right_x - cell * 0.2
	var gw := (4.2 if versus else 5.6) * cell
	var g_top := top + fs * 1.6 + 15 * mini + cell * 0.6
	var g_h := (field.end.y - g_top - cell * 0.5) / 2.0
	if g_h > cell * 2.5:
		_draw_graph(Rect2(gx, g_top, gw, g_h - cell * 0.3), "PPS", 1, 2, 1.0, fs)
		_draw_graph(Rect2(gx, g_top + g_h + cell * 0.2, gw, g_h - cell * 0.3), "APM", 2, 0, 10.0, fs)

	# Callout
	var y := _draw_callout(callout, callout_at, left_x, top + fs * 2.0 + 3 * mini, side - cell, fs)
	if now - finesse_at < 1.6:
		_draw_text(Vector2(left_x, y), "finesse fault", int(fs * 0.8), RED, side - cell, HORIZONTAL_ALIGNMENT_CENTER)

	# Stats
	var lines := []
	if stats.goal > 0:
		lines.append(["Progress", "%d/%d" % [stats.progress, stats.goal]])
	else:
		lines.append(["Lines", str(stats.lines)])
	lines.append_array([
		["Time", _fmt_time(stats.time_ms)], ["PPS", "%.2f" % stats.pps], ["APM", "%.1f" % stats.apm],
		["KPP", "%.2f" % stats.kpp], ["Finesse", str(stats.finesse)], ["Pieces", str(stats.pieces)],
		["Attack", str(stats.attack)],
	])
	y = field.end.y - (lines.size() + 1) * fs * 1.4
	_draw_text(Vector2(left_x, y), stats.mode_name, fs, Color.WHITE)
	for l in lines:
		y += fs * 1.4
		_draw_text(Vector2(left_x, y), l[0], int(fs * 0.85), DIM)
		_draw_text(Vector2(left_x + side * 0.45, y), l[1], int(fs * 0.85), RED if l[0] == "Finesse" and stats.finesse > 0 else Color.WHITE)

	# Cold Clear's board and panel
	var bot_field := Rect2()
	if versus:
		var bot_pos := Vector2(board_pos.x + w * cell + 5.0 * cell, board_pos.y)
		bot_field = _draw_board(bot_board, bot_pos, cell, bot_flashes)
		_draw_meter(bot_field, bot_stats.pending, cell)
		var px := bot_pos.x + w * cell + cell * 0.6
		var pw := side - cell
		_draw_text(Vector2(px, top + fs), "COLD CLEAR", fs, DIM)
		y = top + fs * 2.8
		_draw_text(Vector2(px, y), "APM", int(fs * 1.1), GOLD)
		_draw_text(Vector2(px + pw * 0.5, y), "%.1f" % bot_stats.apm, int(fs * 1.1), GOLD)
		var n: int = bot_stats.nodes
		var bot_lines := [
			["PPS", "%.2f" % bot_stats.pps], ["Attack", str(bot_stats.attack)], ["Lines", str(bot_stats.lines)],
			["Pieces", str(bot_stats.pieces)], ["Incoming", str(bot_stats.pending)],
			["Search", ("%.1fM" % (n / 1e6)) if n >= 1000000 else ("%dk" % (n / 1000))],
			["Speed", "turn-based" if bot_stats.turn_based else "%.1f PPS" % bot_stats.bot_pps],
		]
		if bot_stats.b2b >= 1:
			bot_lines.append(["B2B", "×%d" % bot_stats.b2b])
		if bot_stats.combo >= 1:
			bot_lines.append(["Combo", str(bot_stats.combo)])
		for l in bot_lines:
			y += fs * 1.4
			_draw_text(Vector2(px, y), l[0], int(fs * 0.85), DIM)
			_draw_text(Vector2(px + pw * 0.5, y), l[1], int(fs * 0.85), Color.WHITE)
		_draw_callout(bot_callout, bot_callout_at, px, y + fs * 2.0, pw, fs)

	# State overlays
	match stats.state:
		"countdown":
			_draw_center(field, str(stats.countdown), int(cell * 5), Color.WHITE, cell * 1.5)
			if versus:
				_draw_center(bot_field, str(stats.countdown), int(cell * 5), Color.WHITE, cell * 1.5)
		"playing":
			if now - go_at < 0.5:
				_draw_center(field, "GO!", int(cell * 4), GOLD, cell * 1.2)
				if versus:
					_draw_center(bot_field, "GO!", int(cell * 4), GOLD, cell * 1.2)
		"finished":
			if versus:
				_draw_center(field, "YOU WIN", int(fs * 1.8), GOLD)
				_draw_center(field, "R / Back to rematch", int(fs * 0.8), DIM, fs * 1.6)
			else:
				_draw_center(field, "FINISHED", int(fs * 1.6), GOLD, -fs)
				_draw_center(field, _fmt_time(stats.time_ms), int(fs * 1.4), Color.WHITE, fs * 0.8)
				_draw_center(field, "R / Back to retry", int(fs * 0.8), DIM, fs * 2.4)
		"top_out":
			_draw_center(field, "K.O." if versus else "TOP OUT", int(fs * 1.6), RED)
			_draw_center(field, "R / Back to " + ("rematch" if versus else "retry"), int(fs * 0.8), DIM, fs * 1.6)
	if versus and bot_stats.state == "top_out":
		_draw_center(bot_field, "K.O.", int(fs * 1.6), RED)
