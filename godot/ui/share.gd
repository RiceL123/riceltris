extends RefCounted
## The settings as one short code to share. The core makes and reads the code (riceltris-net's settings_code.rs), so one
## from the website works here and the other way round. Between the two, settings are as the website keeps them: keys are
## KeyboardEvent.code names, and a controller's buttons and axes those of the browser's standard gamepad.

## The keys whose names don't follow from their codes, as letters, digits and the F keys do.
const KEYS := {
	KEY_LEFT: "ArrowLeft", KEY_RIGHT: "ArrowRight", KEY_UP: "ArrowUp", KEY_DOWN: "ArrowDown", KEY_SPACE: "Space", KEY_ENTER: "Enter",
	KEY_TAB: "Tab", KEY_BACKSPACE: "Backspace", KEY_QUOTELEFT: "Backquote", KEY_MINUS: "Minus", KEY_EQUAL: "Equal",
	KEY_BRACKETLEFT: "BracketLeft", KEY_BRACKETRIGHT: "BracketRight", KEY_BACKSLASH: "Backslash", KEY_SEMICOLON: "Semicolon",
	KEY_APOSTROPHE: "Quote", KEY_COMMA: "Comma", KEY_PERIOD: "Period", KEY_SLASH: "Slash", KEY_CAPSLOCK: "CapsLock",
	KEY_INSERT: "Insert", KEY_DELETE: "Delete", KEY_HOME: "Home", KEY_END: "End", KEY_PAGEUP: "PageUp", KEY_PAGEDOWN: "PageDown",
	KEY_MENU: "ContextMenu", KEY_KP_ADD: "NumpadAdd", KEY_KP_SUBTRACT: "NumpadSubtract", KEY_KP_MULTIPLY: "NumpadMultiply",
	KEY_KP_DIVIDE: "NumpadDivide", KEY_KP_PERIOD: "NumpadDecimal", KEY_KP_ENTER: "NumpadEnter", KEY_NUMLOCK: "NumLock",
	KEY_SCROLLLOCK: "ScrollLock", KEY_PAUSE: "Pause", KEY_PRINT: "PrintScreen",
}
## Keys there are two of. Without a side here, a key is both.
const PAIRS := {KEY_SHIFT: "Shift", KEY_CTRL: "Control", KEY_ALT: "Alt", KEY_META: "Meta"}
const SIDES := {KEY_LOCATION_LEFT: "Left", KEY_LOCATION_RIGHT: "Right"}
## A controller's buttons by their place on the browser's.
const BUTTONS := {
	0: JOY_BUTTON_A, 1: JOY_BUTTON_B, 2: JOY_BUTTON_X, 3: JOY_BUTTON_Y, 4: JOY_BUTTON_LEFT_SHOULDER, 5: JOY_BUTTON_RIGHT_SHOULDER,
	8: JOY_BUTTON_BACK, 9: JOY_BUTTON_START, 10: JOY_BUTTON_LEFT_STICK, 11: JOY_BUTTON_RIGHT_STICK, 12: JOY_BUTTON_DPAD_UP,
	13: JOY_BUTTON_DPAD_DOWN, 14: JOY_BUTTON_DPAD_LEFT, 15: JOY_BUTTON_DPAD_RIGHT, 16: JOY_BUTTON_GUIDE,
}
## The triggers, which are buttons there and axes here.
const TRIGGERS := {6: JOY_AXIS_TRIGGER_LEFT, 7: JOY_AXIS_TRIGGER_RIGHT}
## Settings that are the same here and there. One that this app doesn't have is left out of its codes.
const SAME := ["das", "arr", "sdf", "volume", "randomizer", "theme", "accent", "touch", "bot_pps", "bot_think",
	"input_hud", "shake", "effects", "parallax", "versus_intro", "scuffed", "bot_turn_based"]
const NAMES := {"theme": "theme", "skin": "skin", "voice": "voice", "pack": "sound pack", "randomizer": "piece order"}

## The settings the last code took the place of, to put back.
static var replaced := {}


## The code of the settings as they are.
static func own_code(app: Node) -> String:
	var out := {"bot_params": app.bot_params, "keys": {}, "pad": {}, "shortcuts": {}}
	for k: String in SAME:
		if app.cfg.has(k):
			out[k] = app.cfg[k]
	var skin: String = app.cfg.skin
	out.skin = "Classic" if skin == "" else (skin.trim_prefix("builtin:") if skin.begins_with("builtin:") else "file:" + skin)
	var sounds: String = app.cfg.sound_pack
	if sounds == "" or sounds.begins_with("voice:"):
		out.voice = "Classic" if sounds == "" else sounds.trim_prefix("voice:")
		out.pack = ""
	else:
		out.pack = sounds
	for action: String in app.ACTION_ORDER:
		out.keys[action] = []
		out.pad[action] = []
		for e in InputMap.action_get_events(action):
			if app.is_pad(e):
				var name := pad_name(e)
				if name != "":
					out.pad[action].append(name)
			elif e is InputEventKey:
				out.keys[action].append_array(key_names(e))
	for id: String in app.SHORTCUTS:
		var e: InputEventKey = app.shortcuts.get(id)
		var names := key_names(e) if e else []
		out.shortcuts[id] = "" if names.is_empty() else "%s%s%s%s" % ["Mod+" if e.ctrl_pressed else "", "Alt+" if e.alt_pressed else "",
			"Shift+" if e.shift_pressed else "", names[0]]
	return RiceltrisGame.settings_code(JSON.stringify(out))


## What a code holds: {settings, skipped, about}, or {error}.
static func read_code(text: String) -> Dictionary:
	return JSON.parse_string(RiceltrisGame.read_settings_code(text))


## Plays with the settings `read` from a code. Returns what could not be had here, and stays as it was.
static func use(app: Node, read: Dictionary) -> Array[String]:
	var s: Dictionary = read.settings
	var kept: Array[String] = []
	for k: String in read.skipped:
		kept.append("Kept your %s, as this version doesn't know the one in the code." % NAMES.get(k, k))
	replaced = _held(app)
	for k: String in SAME:
		if s.has(k) and app.cfg.has(k):
			app.cfg[k] = type_convert(s[k], typeof(app.cfg[k]))
	if s.has("skin"):
		var skin: String = s.skin
		var value := "" if skin == "Classic" else (skin.trim_prefix("file:") if skin.begins_with("file:") else "builtin:" + skin)
		if value in app.skin_choices():
			app.cfg.skin = value
		else:
			kept.append("Kept your skin, as “%s” isn't added here." % value.trim_prefix("builtin:"))
	var pack: String = s.get("pack", "")
	if pack != "":
		if DirAccess.dir_exists_absolute(app.SOUND_DIR) and pack in DirAccess.get_directories_at(app.SOUND_DIR):
			app.cfg.sound_pack = pack
		else:
			kept.append("Kept your sounds, as the pack “%s” isn't added here." % pack)
	elif s.has("pack") and s.has("voice"):
		app.cfg.sound_pack = "" if s.voice == "Classic" else "voice:" + str(s.voice)
	app.bot_params = s.get("bot_params", app.bot_params)
	var lost: Array[String] = []
	for action: String in app.ACTION_ORDER:
		var events := InputMap.action_get_events(action)
		if s.has("keys"):
			events = events.filter(app.is_pad) + _keys(s.keys.get(action, []), lost)
		if s.has("pad"):
			events = events.filter(func(e: InputEvent) -> bool: return not app.is_pad(e))
			for name: String in s.pad.get(action, []):
				var e := pad_event(app, name)
				if e:
					events.append(e)
				else:
					lost.append(name)
		_bind(action, events)
	if s.has("shortcuts"):
		for id: String in app.SHORTCUTS:
			app.shortcuts[id] = _chord(app, s.shortcuts.get(id, ""))
	if not lost.is_empty():
		kept.append("Left out what this app has no key or button for: %s." % ", ".join(lost))
	_show(app)
	return kept


## Puts back what the last code replaced.
static func undo(app: Node) -> void:
	for k: String in replaced.cfg:
		app.cfg[k] = replaced.cfg[k]
	app.bot_params = replaced.bot_params
	app.shortcuts = replaced.shortcuts
	for action: String in replaced.bindings:
		_bind(action, replaced.bindings[action])
	replaced = {}
	_show(app)


static func _held(app: Node) -> Dictionary:
	var out := {"cfg": {"skin": app.cfg.skin, "sound_pack": app.cfg.sound_pack}, "bot_params": app.bot_params.duplicate(),
		"shortcuts": app.shortcuts.duplicate(), "bindings": {}}
	for k: String in SAME:
		if app.cfg.has(k):
			out.cfg[k] = app.cfg[k]
	for action: String in app.ACTION_ORDER:
		out.bindings[action] = InputMap.action_get_events(action)
	return out


## Has everything take up the settings as they now are, and keeps them.
static func _show(app: Node) -> void:
	app.game.reset_bot_params()
	for k: String in app.bot_params:
		app.game.set_bot_param(k, app.bot_params[k])
	app.load_skin()
	app.load_sound_pack()
	app.pick_theme(app.cfg.theme)
	app._refresh_chips()


static func _bind(action: String, events: Array) -> void:
	InputMap.action_erase_events(action)
	for e: InputEvent in events:
		InputMap.action_add_event(action, e)


static func key_names(e: InputEventKey) -> Array:
	var code: Key = e.physical_keycode if e.physical_keycode != KEY_NONE else e.keycode
	if PAIRS.has(code):
		var sides: Array = [SIDES[e.location]] if SIDES.has(e.location) else SIDES.values()
		return sides.map(func(side: String) -> String: return PAIRS[code] + side)
	if code >= KEY_A and code <= KEY_Z:
		return ["Key" + char(code)]
	if code >= KEY_0 and code <= KEY_9:
		return ["Digit" + char(code)]
	if code >= KEY_KP_0 and code <= KEY_KP_9:
		return ["Numpad%d" % (code - KEY_KP_0)]
	if code >= KEY_F1 and code <= KEY_F12:
		return ["F%d" % (code - KEY_F1 + 1)]
	return [KEYS[code]] if KEYS.has(code) else []


## The key called `name`, or null for one there is no code for here.
static func key_event(name: String) -> InputEventKey:
	var e := InputEventKey.new()
	for code: Key in PAIRS:
		for side: int in SIDES:
			if name == PAIRS[code] + SIDES[side]:
				e.physical_keycode = code
				e.location = side as KeyLocation
				return e
	var last := name.right(1)
	if name.length() == 4 and name.begins_with("Key") and last >= "A" and last <= "Z":
		e.physical_keycode = last.unicode_at(0) as Key
	elif name.length() == 6 and name.begins_with("Digit") and last.is_valid_int():
		e.physical_keycode = last.unicode_at(0) as Key
	elif name.length() == 7 and name.begins_with("Numpad") and last.is_valid_int():
		e.physical_keycode = (KEY_KP_0 + int(last)) as Key
	elif name.begins_with("F") and int(name.substr(1)) in range(1, 13):
		e.physical_keycode = (KEY_F1 + int(name.substr(1)) - 1) as Key
	else:
		var code: Variant = KEYS.find_key(name)
		if code == null:
			return null
		e.physical_keycode = code
	return e


## The keys of one move. The two of a pair are one key here.
static func _keys(names: Array, lost: Array[String]) -> Array[InputEvent]:
	var out: Array[InputEvent] = []
	for name: String in names:
		var e := key_event(name)
		if e == null:
			lost.append(name)
			continue
		var other := out.find_custom(func(x: InputEventKey) -> bool: return x.physical_keycode == e.physical_keycode)
		if other >= 0:
			(out[other] as InputEventKey).location = KEY_LOCATION_UNSPECIFIED
		else:
			out.append(e)
	return out


static func _chord(app: Node, chord: String) -> InputEventKey:
	var parts := chord.split("+")
	var e := key_event(parts[-1])
	if e == null or PAIRS.has(e.physical_keycode):
		return null
	return app._chord(e.physical_keycode, "Mod" in parts, "Alt" in parts, "Shift" in parts)


static func pad_name(e: InputEvent) -> String:
	if e is InputEventJoypadButton:
		var at: Variant = BUTTONS.find_key(e.button_index)
		return "b%d" % at if at != null else ""
	var trigger: Variant = TRIGGERS.find_key(e.axis)
	if trigger != null:
		return "b%d" % trigger
	return "a%d%s" % [e.axis, "-" if e.axis_value < 0 else "+"] if e.axis <= JOY_AXIS_RIGHT_Y else ""


static func pad_event(app: Node, name: String) -> InputEvent:
	var n := int(name.substr(1))
	if name.begins_with("b"):
		if TRIGGERS.has(n):
			return app._axis(TRIGGERS[n], 1.0)
		return app._btn(BUTTONS[n]) if BUTTONS.has(n) else null
	return app._axis(n, -1.0 if name.ends_with("-") else 1.0) if n <= JOY_AXIS_RIGHT_Y else null
